use async_trait::async_trait;
use chrono::NaiveDate;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use serde_json::Value;
use std::collections::HashSet;
use tracing::{info, warn};

use crate::browser::try_browser;
use crate::error::{JobSpyError, Result};
use crate::model::{
    Compensation, CompensationInterval, DescriptionFormat, JobPost, Location, Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

const API_URL: &str = "https://www.ziprecruiter.com/jobs-search";

pub struct ZipRecruiterScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl ZipRecruiterScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Firefox136)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn build_params(&self, input: &ScraperInput, page: u32) -> Vec<(String, String)> {
        let mut params = Vec::new();

        if let Some(ref term) = input.search_term {
            params.push(("search".to_string(), term.clone()));
        }

        params.push(("page".to_string(), page.to_string()));
        params.push(("num_per_page".to_string(), "20".to_string()));

        if let Some(ref loc) = input.location {
            params.push(("location".to_string(), loc.clone()));
        }

        if input.distance > 0 {
            params.push(("radius".to_string(), input.distance.to_string()));
        }

        if let Some(hours) = input.hours_old {
            let days = (hours / 24).max(1);
            params.push(("days_ago".to_string(), days.to_string()));
        }

        if input.is_remote {
            params.push(("remote".to_string(), "1".to_string()));
        }

        params
    }

    fn format_description(&self, text: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => text.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(text),
            DescriptionFormat::Plain => html_to_plain(text),
        }
    }

    fn parse_interval(s: &str) -> CompensationInterval {
        match s.to_lowercase().as_str() {
            "hourly" | "hour" => CompensationInterval::Hourly,
            "daily" | "day" => CompensationInterval::Daily,
            "weekly" | "week" => CompensationInterval::Weekly,
            "monthly" | "month" => CompensationInterval::Monthly,
            _ => CompensationInterval::Yearly,
        }
    }

    fn parse_job_from_html(&self, card: &scraper::ElementRef<'_>, input: &ScraperInput) -> Option<JobPost> {
        // Try multiple selectors for title (data-testid selectors for current ZipRecruiter)
        let title_selectors = [
            "h2[data-testid=\"job-card-title\"]",
            "h2[data-testid=\"job-card-title\"] a",
            "a[data-testid=\"job-card-link\"]",
            "h2.job_title a",
            "a.job_link",
            "h2 a",
            "a[class*='job']",
            "a[class*='Job']",
            "h2",
        ];

        let mut title = String::new();
        let mut job_url: Option<String> = None;

        for sel_str in &title_selectors {
            if let Ok(sel) = Selector::parse(sel_str) {
                if let Some(elem) = card.select(&sel).next() {
                    let text = elem.text().collect::<String>().trim().to_string();
                    if !text.is_empty() {
                        title = text;
                        job_url = elem.value().attr("href").map(|h| {
                            if h.starts_with("http") { h.to_string() } else { format!("https://www.ziprecruiter.com{}", h) }
                        });
                        break;
                    }
                }
            }
        }

        // If still no URL, check the card itself (might be an <a> tag)
        if job_url.is_none() {
            if let Some(href) = card.value().attr("href") {
                job_url = Some(if href.starts_with("http") { href.to_string() } else { format!("https://www.ziprecruiter.com{}", href) });
            }
        }

        if title.is_empty() {
            return None;
        }

        // Company - try data-testid selectors first
        let company_selectors = [
            "span[data-testid=\"job-card-company\"]",
            "a[data-testid=\"job-card-company\"]",
            "a.t_org_link",
            "p.company_name",
            "span.company_name",
            "a[class*='company']",
            "a[class*='Company']",
            "span[class*='company']",
            "span[class*='Company']",
        ];
        let mut company_name: Option<String> = None;
        for sel_str in &company_selectors {
            if let Ok(sel) = Selector::parse(sel_str) {
                if let Some(elem) = card.select(&sel).next() {
                    let text = elem.text().collect::<String>().trim().to_string();
                    if !text.is_empty() {
                        company_name = Some(text);
                        break;
                    }
                }
            }
        }

        // Location - try data-testid selectors first
        let location_selectors = [
            "span[data-testid=\"job-card-location\"]",
            "p[data-testid=\"job-card-location\"]",
            "p.location",
            "span.location",
            "span[class*='location']",
            "span[class*='Location']",
            "div[class*='location']",
        ];
        let mut location_text: Option<String> = None;
        for sel_str in &location_selectors {
            if let Ok(sel) = Selector::parse(sel_str) {
                if let Some(elem) = card.select(&sel).next() {
                    let text = elem.text().collect::<String>().trim().to_string();
                    if !text.is_empty() {
                        location_text = Some(text);
                        break;
                    }
                }
            }
        }

        let location = location_text.map(|loc_str| {
            let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
            Location {
                city: parts.first().map(|s| s.trim().to_string()),
                state: parts.get(1).map(|s| s.trim().to_string()),
                country: input.country.clone(),
            }
        });

        // Salary
        let salary_selectors = [
            "span[data-testid=\"job-card-salary\"]",
            "span.salary_estimate",
            "p.salary",
            "span[class*='salary']",
            "span[class*='Salary']",
        ];
        let mut _salary_text: Option<String> = None;
        for sel_str in &salary_selectors {
            if let Ok(sel) = Selector::parse(sel_str) {
                if let Some(elem) = card.select(&sel).next() {
                    let text = elem.text().collect::<String>().trim().to_string();
                    if !text.is_empty() {
                        _salary_text = Some(text);
                        break;
                    }
                }
            }
        }

        // Description snippet
        let desc_selectors = [
            "p.job_snippet",
            "div.job_snippet",
            "p[class*='snippet']",
            "span[class*='snippet']",
            "div[class*='snippet']",
            "p[class*='description']",
        ];
        let mut description: Option<String> = None;
        for sel_str in &desc_selectors {
            if let Ok(sel) = Selector::parse(sel_str) {
                if let Some(elem) = card.select(&sel).next() {
                    let text = elem.text().collect::<String>().trim().to_string();
                    if !text.is_empty() {
                        description = Some(self.format_description(&text, &input.description_format));
                        break;
                    }
                }
            }
        }

        let emails = description.as_deref().map(extract_emails).unwrap_or_default();
        let job_type = description.as_deref().map(extract_job_type).unwrap_or_default();

        // Date
        let date_sel = Selector::parse("time, span.posted_time, span[class*='posted']").ok()?;
        let _date_posted = card.select(&date_sel).next()
            .and_then(|e| {
                if let Some(dt) = e.value().attr("datetime") {
                    NaiveDate::parse_from_str(dt, "%Y-%m-%d").ok()
                } else {
                    let text = e.text().collect::<String>().trim().to_string();
                    NaiveDate::parse_from_str(&text, "%Y-%m-%d").ok()
                }
            });

        // Generate ID from URL
        let id = job_url.as_deref()
            .map(|u| u.split('/').filter(|s| !s.is_empty()).last().unwrap_or("unknown").to_string());

        Some(JobPost {
            id,
            site: Site::ZipRecruiter,
            job_url,
            title: Some(title),
            company_name,
            location,
            description,
            job_type,
            emails,
            is_remote: input.is_remote,
            ..Default::default()
        })
    }

    fn parse_job(&self, job_val: &Value, input: &ScraperInput) -> Option<JobPost> {
        let id = job_val
            .get("id")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let title = job_val
            .get("name")
            .and_then(|v| v.as_str())
            .map(String::from);

        let company_name = job_val
            .get("hiring_company")
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .map(String::from);

        let job_url = job_val
            .get("url")
            .and_then(|v| v.as_str())
            .map(String::from);

        let snippet = job_val
            .get("snippet")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let description = if snippet.is_empty() {
            None
        } else {
            Some(self.format_description(snippet, &input.description_format))
        };

        let emails = description
            .as_deref()
            .map(extract_emails)
            .unwrap_or_default();

        let job_type = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        let city = job_val
            .get("city")
            .and_then(|v| v.as_str())
            .map(String::from);
        let state = job_val
            .get("state")
            .and_then(|v| v.as_str())
            .map(String::from);

        let location = if city.is_some() || state.is_some() {
            Some(Location {
                city,
                state,
                country: input.country.clone(),
            })
        } else {
            None
        };

        let salary_min = job_val.get("salary_min").and_then(|v| v.as_f64());
        let salary_max = job_val.get("salary_max").and_then(|v| v.as_f64());
        let salary_interval = job_val
            .get("salary_interval")
            .and_then(|v| v.as_str())
            .unwrap_or("yearly");

        let compensation = if salary_min.is_some() || salary_max.is_some() {
            Some(Compensation {
                interval: Some(Self::parse_interval(salary_interval)),
                min_amount: salary_min,
                max_amount: salary_max,
                currency: Some("USD".to_string()),
            })
        } else {
            None
        };

        let date_posted = job_val
            .get("posted_time")
            .and_then(|v| v.as_str())
            .and_then(|s| {
                // Try ISO format first, then common date formats
                NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(&s[..10], "%Y-%m-%d"))
                    .ok()
            });

        Some(JobPost {
            id,
            site: Site::ZipRecruiter,
            job_url,
            title,
            company_name,
            location,
            description,
            job_type,
            compensation,
            date_posted,
            emails,
            is_remote: input.is_remote,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for ZipRecruiterScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }

            let params = self.build_params(input, page);

            let resp = self
                .client
                .get(API_URL)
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
                .query(&params)
                .send()
                .await
                .map_err(|e| {
                    JobSpyError::ZipRecruiter(format!("HTTP request failed: {}", e))
                })?;

            if !resp.status().is_success() {
                warn!("ZipRecruiter returned HTTP {}", resp.status());
                break;
            }

            let body_text = resp
                .text()
                .await
                .map_err(|e| {
                    JobSpyError::ZipRecruiter(format!("Failed to read response: {}", e))
                })?;

            // Try JSON parsing first (in case the response is JSON)
            if let Ok(body) = serde_json::from_str::<Value>(&body_text) {
                let job_list = match body.get("jobs").and_then(|j| j.as_array()) {
                    Some(j) if !j.is_empty() => j.clone(),
                    _ => Vec::new(),
                };

                if !job_list.is_empty() {
                    for job_val in &job_list {
                        if all_jobs.len() >= input.results_wanted as usize {
                            break;
                        }
                        if let Some(job) = self.parse_job(job_val, input) {
                            if let Some(ref id) = job.id {
                                if seen_ids.insert(id.clone()) {
                                    all_jobs.push(job);
                                }
                            } else {
                                all_jobs.push(job);
                            }
                        }
                    }
                    page += 1;
                    continue;
                }
            }

            // Fall back to HTML parsing
            info!("ZipRecruiter: parsing HTML response ({} bytes)", body_text.len());
            let document = Html::parse_document(&body_text);
            let card_sel = Selector::parse("article[data-testid=\"job-card\"], a[data-testid=\"job-card-link\"], article.job_result, div.job_content, article[class*='job'], div[class*='job_result'], div.job_result_card").unwrap();
            let cards: Vec<_> = document.select(&card_sel).collect();

            if cards.is_empty() {
                // Try broader selectors
                let broad_sel = Selector::parse("div[data-job-id], li[class*='job'], div.job-listing, div[class*='JobCard'], div[class*='job-card'], div[class*='job-listing']").unwrap();
                let broad_cards: Vec<_> = document.select(&broad_sel).collect();
                if broad_cards.is_empty() {
                    info!("ZipRecruiter: no job cards found in HTML");
                    break;
                }
                for card in &broad_cards {
                    if all_jobs.len() >= input.results_wanted as usize {
                        break;
                    }
                    if let Some(job) = self.parse_job_from_html(card, input) {
                        if let Some(ref id) = job.id {
                            if seen_ids.insert(id.clone()) {
                                all_jobs.push(job);
                            }
                        } else {
                            all_jobs.push(job);
                        }
                    }
                }
            } else {
                for card in &cards {
                    if all_jobs.len() >= input.results_wanted as usize {
                        break;
                    }
                    if let Some(job) = self.parse_job_from_html(card, input) {
                        if let Some(ref id) = job.id {
                            if seen_ids.insert(id.clone()) {
                                all_jobs.push(job);
                            }
                        } else {
                            all_jobs.push(job);
                        }
                    }
                }
            }

            page += 1;
        }

        // Browser fallback: if no jobs found, try headless Chrome
        if all_jobs.is_empty() {
            info!("ZipRecruiter: no jobs from HTTP, falling back to headless browser");
            let params = self.build_params(input, 1);
            let browser_url = {
                let mut u = url::Url::parse(API_URL).unwrap();
                for (k, v) in &params {
                    u.query_pairs_mut().append_pair(k, v);
                }
                u.to_string()
            };
            let input_clone = input.clone();
            let browser_result = tokio::task::spawn_blocking(move || {
                let browser = try_browser()?;
                browser.fetch_rendered_html(
                    &browser_url,
                    Some("article[data-testid=\"job-card\"], a[data-testid=\"job-card-link\"], article.job_result, div.job_content, div.job_result_card"),
                    8,
                ).ok()
            }).await;

            if let Ok(Some(html)) = browser_result {
                let document = Html::parse_document(&html);
                let card_sel = Selector::parse("article[data-testid=\"job-card\"], a[data-testid=\"job-card-link\"], article.job_result, div.job_content, article[class*='job'], div[class*='job_result'], div.job_result_card, div[class*='JobCard'], div[class*='job-card']").unwrap();
                let cards: Vec<_> = document.select(&card_sel).collect();
                info!("ZipRecruiter: browser fallback found {} cards", cards.len());
                for card in &cards {
                    if all_jobs.len() >= input_clone.results_wanted as usize {
                        break;
                    }
                    if let Some(job) = self.parse_job_from_html(card, &input_clone) {
                        if let Some(ref id) = job.id {
                            if seen_ids.insert(id.clone()) {
                                all_jobs.push(job);
                            }
                        } else {
                            all_jobs.push(job);
                        }
                    }
                }
            }
        }

        Ok(JobResponse { jobs: all_jobs })
    }
}
