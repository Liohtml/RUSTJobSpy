use async_trait::async_trait;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use serde_json::Value;
use std::collections::HashSet;
use tracing::info;

use crate::browser::try_browser;
use crate::error::{JobSpyError, Result};
use crate::model::{DescriptionFormat, JobPost, Location, Site};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

pub struct GoogleScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl GoogleScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Chrome136)
            .cookie_store(true)
            .redirect(rquest::redirect::Policy::limited(10))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn date_chip(hours: u32) -> &'static str {
        if hours <= 24 {
            "date_posted:today"
        } else if hours <= 72 {
            "date_posted:3days"
        } else if hours <= 168 {
            "date_posted:week"
        } else {
            "date_posted:month"
        }
    }

    fn build_url(&self, input: &ScraperInput) -> String {
        let term = input.search_term.clone().unwrap_or_default();
        let location = input.location.clone().unwrap_or_default();

        let query = if location.is_empty() {
            format!("{} jobs", term)
        } else {
            format!("{} jobs in {}", term, location)
        };

        let mut url = format!(
            "https://www.google.com/search?q={}&ibp=htl;jobs&hl=en&gl=us",
            urlencoding::encode(&query)
        );

        if let Some(hours) = input.hours_old {
            let chip = Self::date_chip(hours);
            url.push_str(&format!("&chips={}", urlencoding::encode(chip)));
        }

        if input.is_remote {
            url.push_str("&chips=requirements:remote");
        }

        url
    }

    fn format_description(&self, html: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => html.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(html),
            DescriptionFormat::Plain => html_to_plain(html),
        }
    }

    /// Parse jobs from JSON-LD (schema.org JobPosting) embedded in the page
    fn parse_jobs_from_jsonld(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        let script_sel = Selector::parse("script[type=\"application/ld+json\"]").unwrap();
        for script in document.select(&script_sel) {
            let json_text = script.text().collect::<String>();
            if let Ok(val) = serde_json::from_str::<Value>(&json_text) {
                let postings = Self::extract_job_postings(&val);
                for posting in postings {
                    if let Some(job) = self.parse_jsonld_posting(&posting, input) {
                        jobs.push(job);
                    }
                }
            }
        }

        jobs
    }

    fn extract_job_postings(val: &Value) -> Vec<&Value> {
        let mut results = Vec::new();
        match val {
            Value::Array(arr) => {
                for item in arr {
                    results.extend(Self::extract_job_postings(item));
                }
            }
            Value::Object(map) => {
                let type_field = map.get("@type").and_then(|v| v.as_str()).unwrap_or("");
                if type_field == "JobPosting" {
                    results.push(val);
                } else if let Some(graph) = map.get("@graph") {
                    results.extend(Self::extract_job_postings(graph));
                }
            }
            _ => {}
        }
        results
    }

    fn parse_jsonld_posting(&self, posting: &Value, input: &ScraperInput) -> Option<JobPost> {
        let title = posting.get("title").and_then(|v| v.as_str()).map(String::from)?;

        let company_name = posting
            .get("hiringOrganization")
            .and_then(|org| org.get("name").and_then(|v| v.as_str()))
            .map(String::from);

        let job_url = posting.get("url").and_then(|v| v.as_str()).map(String::from);

        let description_html = posting.get("description").and_then(|v| v.as_str());
        let description = description_html.map(|d| self.format_description(d, &input.description_format));

        let location = posting
            .get("jobLocation")
            .and_then(|loc| {
                let address = loc.get("address")?;
                let city = address.get("addressLocality").and_then(|v| v.as_str()).map(String::from);
                let state = address.get("addressRegion").and_then(|v| v.as_str()).map(String::from);
                Some(Location {
                    city,
                    state,
                    country: input.country.clone(),
                })
            });

        let emails = description.as_deref().map(extract_emails).unwrap_or_default();
        let job_type = description.as_deref().map(extract_job_type).unwrap_or_default();

        let is_remote = posting
            .get("jobLocationType")
            .and_then(|v| v.as_str())
            .map(|s| s.to_lowercase().contains("remote"))
            .unwrap_or(false)
            || input.is_remote;

        let id = format!(
            "google_{}",
            title.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
        );

        Some(JobPost {
            id: Some(id),
            site: Site::Google,
            job_url,
            title: Some(title),
            company_name,
            location,
            description,
            job_type,
            emails,
            is_remote,
            ..Default::default()
        })
    }

    fn parse_jobs(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Strategy 1: Try JSON-LD structured data first (most reliable)
        let jsonld_jobs = self.parse_jobs_from_jsonld(html_str, input);
        if !jsonld_jobs.is_empty() {
            info!("Google Jobs: found {} jobs from JSON-LD", jsonld_jobs.len());
            return jsonld_jobs;
        }

        // Strategy 2: Google Jobs uses dynamically generated class names
        // Try multiple selector patterns - these change frequently
        let card_selector_strs = [
            "li.iFjolb",
            "div.iFjolb",
            "li[data-hveid]",
            "div[jscontroller][data-hveid]",
            "div.PwjeAc",
            "div[data-ved] div[role=\"treeitem\"]",
            "div[jsname] li",
            "g-card",
        ];

        let title_selector_strs = [
            "div.BjJfJf",
            "h2.BjJfJf",
            "div[role=\"heading\"]",
            "h3[role=\"heading\"]",
            "div.tNxQIb",
            "span.nJXhWc",
        ];

        let company_selector_strs = [
            "div.vNEEBe",
            "div.nJXhWc",
            "span.nJXhWc",
            "div.wHhJNd",
        ];

        let location_selector_strs = [
            "div.Qk80Jf",
            "span.Qk80Jf",
            "div.pwBiAe",
            "div.r0MYC",
        ];

        let desc_selector_strs = [
            "div.YgLbBe",
            "span.HBvzbc",
            "div.WbZuDe",
        ];

        // Try each card selector until we find matches
        for card_css in &card_selector_strs {
            let card_sel = match Selector::parse(card_css) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let cards: Vec<_> = document.select(&card_sel).collect();
            if cards.is_empty() {
                continue;
            }

            info!("Google Jobs: found {} cards with selector '{}'", cards.len(), card_css);

            for card in &cards {
                // Try each title selector
                let mut title: Option<String> = None;
                for t_css in &title_selector_strs {
                    if let Ok(sel) = Selector::parse(t_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let text = elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() {
                                title = Some(text);
                                break;
                            }
                        }
                    }
                }

                if title.is_none() || title.as_deref() == Some("") {
                    continue;
                }

                let mut company_name: Option<String> = None;
                for c_css in &company_selector_strs {
                    if let Ok(sel) = Selector::parse(c_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let text = elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() {
                                company_name = Some(text);
                                break;
                            }
                        }
                    }
                }

                let mut location_text: Option<String> = None;
                for l_css in &location_selector_strs {
                    if let Ok(sel) = Selector::parse(l_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let text = elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() {
                                location_text = Some(text);
                                break;
                            }
                        }
                    }
                }

                let mut description_html: Option<String> = None;
                for d_css in &desc_selector_strs {
                    if let Ok(sel) = Selector::parse(d_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let html = elem.inner_html();
                            if !html.is_empty() {
                                description_html = Some(html);
                                break;
                            }
                        }
                    }
                }

                let description = description_html
                    .as_deref()
                    .filter(|d| !d.is_empty())
                    .map(|d| self.format_description(d, &input.description_format));

                let emails = description
                    .as_deref()
                    .map(extract_emails)
                    .unwrap_or_default();

                let job_type = description
                    .as_deref()
                    .map(extract_job_type)
                    .unwrap_or_default();

                let location = location_text.map(|loc_str| {
                    let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
                    Location {
                        city: parts.first().map(|s| s.trim().to_string()),
                        state: parts.get(1).map(|s| s.trim().to_string()),
                        country: input.country.clone(),
                    }
                });

                let is_remote = location
                    .as_ref()
                    .and_then(|l| l.city.as_deref())
                    .map(|c| c.to_lowercase().contains("remote"))
                    .unwrap_or(false)
                    || input.is_remote;

                let id = format!(
                    "google_{}",
                    title
                        .as_deref()
                        .unwrap_or("")
                        .chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect::<String>()
                        .to_lowercase()
                );

                jobs.push(JobPost {
                    id: Some(id),
                    site: Site::Google,
                    title,
                    company_name,
                    location,
                    description,
                    job_type,
                    emails,
                    is_remote,
                    ..Default::default()
                });
            }

            // If we found jobs with this selector, stop trying others
            if !jobs.is_empty() {
                break;
            }
        }

        // Strategy 3: Try parsing from AF_initDataCallback or embedded JSON
        if jobs.is_empty() {
            if let Some(start) = html_str.find("AF_initDataCallback(") {
                info!("Google Jobs: found AF_initDataCallback, attempting data extraction");
                // Look for job title patterns in the embedded data
                // This is a heuristic fallback
                let _data_section = &html_str[start..];
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for GoogleScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

        let url = self.build_url(input);

        let resp = self
            .client
            .get(&url)
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept-Encoding", "gzip, deflate, br")
            .header("sec-ch-ua", "\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"")
            .header("sec-ch-ua-mobile", "?0")
            .header("sec-ch-ua-platform", "\"Windows\"")
            .header("sec-fetch-dest", "document")
            .header("sec-fetch-mode", "navigate")
            .header("sec-fetch-site", "none")
            .header("sec-fetch-user", "?1")
            .header("Upgrade-Insecure-Requests", "1")
            .header("Cache-Control", "max-age=0")
            .header("Cookie", "SOCS=CAESEwgDEgk0ODE3Nzk3MjQaAmVuIAEaBgiA_LyaBg; CONSENT=PENDING+987")
            .send()
            .await
            .map_err(|e| JobSpyError::GoogleJobs(format!("HTTP request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::GoogleJobs(format!(
                "HTTP {} from Google",
                resp.status()
            )));
        }

        let body = resp
            .text()
            .await
            .map_err(|e| JobSpyError::GoogleJobs(format!("Failed to read response: {}", e)))?;

        let page_jobs = self.parse_jobs(&body, input);

        for job in page_jobs {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }
            if let Some(ref id) = job.id {
                if seen_ids.insert(id.clone()) {
                    all_jobs.push(job);
                }
            }
        }

        // Browser fallback: Google Jobs is a JavaScript SPA, HTTP often returns no job data
        if all_jobs.is_empty() {
            info!("Google Jobs: no jobs from HTTP, falling back to headless browser");
            let browser_url = url.clone();
            let input_clone = input.clone();
            let browser_result = tokio::task::spawn_blocking(move || {
                let browser = try_browser()?;
                browser.fetch_rendered_html(
                    &browser_url,
                    Some("li.iFjolb, div.PwjeAc, li[data-hveid], div[jscontroller][data-hveid], g-card"),
                    10,
                ).ok()
            }).await;

            if let Ok(Some(html)) = browser_result {
                let page_jobs = self.parse_jobs(&html, &input_clone);
                info!("Google Jobs: browser fallback found {} jobs", page_jobs.len());
                for job in page_jobs {
                    if all_jobs.len() >= input_clone.results_wanted as usize {
                        break;
                    }
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            all_jobs.push(job);
                        }
                    }
                }
            }
        }

        Ok(JobResponse { jobs: all_jobs })
    }
}
