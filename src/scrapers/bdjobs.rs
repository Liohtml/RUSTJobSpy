use async_trait::async_trait;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::browser::try_browser;
use crate::error::{JobSpyError, Result};
use crate::model::{Country, JobPost, Location, Site};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};

const BASE_URL: &str = "https://jobs.bdjobs.com";

pub struct BDJobsScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl BDJobsScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Safari18)
            .timeout(std::time::Duration::from_secs(30))
            .redirect(rquest::redirect::Policy::limited(5))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn build_urls(&self, input: &ScraperInput) -> Vec<String> {
        let term = input
            .search_term
            .as_deref()
            .unwrap_or("")
            .to_string();

        vec![
            // Old ASP-based URL (non-SPA, more likely to have parseable HTML)
            format!(
                "{}/jobsearch.asp?txtsearch={}&Atea=&Atea1=&Loc=&QF=&Exp=&JP=&SP=&Salaryr=&age=&I=&fcat=&SL=&sft=&chbJobNature=&Degree=&CSID=",
                BASE_URL,
                urlencoding::encode(&term)
            ),
            // New Angular SPA URL (fallback)
            format!(
                "https://bdjobs.com/h/jobs/?txtsearch={}",
                urlencoding::encode(&term)
            ),
        ]
    }

    fn parse_jobs(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Try multiple strategies for finding job cards on BDJobs
        // Strategy 1: norm_row divs (older layout)
        // Strategy 2: job-list-item / job-title-text (newer layout)
        // Strategy 3: table-based layout
        // Strategy 4: broad div[class*='job'] catch-all

        let card_selectors = [
            "div#topJobsBG div.norm_row",
            "div.job-list-top",
            "div.job-list-item",
            "div.norm_job",
            "div[class*='job-list']",
            "div[class*='job_seen']",
            "table.job-list-table tr",
        ];

        let title_selectors = [
            "a.job-title-text",
            "div.job-title a",
            "a[class*='title']",
            "h2 a",
            "a.ttl",
            "td a",
        ];

        let company_selectors = [
            "span.comp-name",
            "a.comp-name",
            "div.comp-name-text",
            "span.comp-name-text",
            "span[class*='comp']",
            "div.company a",
        ];

        let location_selectors = [
            "span.loction-text",
            "div.loction-text",
            "span[class*='location']",
            "div.location",
            "span.loc",
        ];

        // Try each card selector until we find matches
        for card_css in &card_selectors {
            let card_sel = match Selector::parse(card_css) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let cards: Vec<_> = document.select(&card_sel).collect();
            if cards.is_empty() {
                continue;
            }

            info!("BDJobs: found {} cards with selector '{}'", cards.len(), card_css);

            for card in cards {
                let mut title: Option<String> = None;
                let mut href: Option<String> = None;

                // Try each title selector
                for title_css in &title_selectors {
                    if let Ok(sel) = Selector::parse(title_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let text = elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() {
                                title = Some(text);
                                href = elem.value().attr("href").map(String::from);
                                break;
                            }
                        }
                    }
                }

                // If no title found with specific selectors, try any <a> tag
                if title.is_none() {
                    if let Ok(sel) = Selector::parse("a") {
                        for a_elem in card.select(&sel) {
                            let text = a_elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() && text.len() > 5 {
                                // Skip very short links
                                title = Some(text);
                                href = a_elem.value().attr("href").map(String::from);
                                break;
                            }
                        }
                    }
                }

                if title.is_none() || title.as_deref() == Some("") {
                    continue;
                }

                let job_url = href.map(|h| {
                    if h.starts_with("http") {
                        h.to_string()
                    } else {
                        format!("{}/{}", BASE_URL, h.trim_start_matches('/'))
                    }
                });

                // Company
                let mut company_name: Option<String> = None;
                for comp_css in &company_selectors {
                    if let Ok(sel) = Selector::parse(comp_css) {
                        if let Some(elem) = card.select(&sel).next() {
                            let text = elem.text().collect::<String>().trim().to_string();
                            if !text.is_empty() {
                                company_name = Some(text);
                                break;
                            }
                        }
                    }
                }

                // Location
                let mut location_text: Option<String> = None;
                for loc_css in &location_selectors {
                    if let Ok(sel) = Selector::parse(loc_css) {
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
                        country: Some(Country::Bangladesh),
                    }
                });

                // Generate ID from URL or title
                let id = job_url
                    .as_deref()
                    .map(|u| {
                        u.split('/')
                            .rfind(|s| !s.is_empty())
                            .unwrap_or("unknown")
                            .to_string()
                    })
                    .or_else(|| {
                        title.as_deref().map(|t| {
                            t.chars()
                                .filter(|c| c.is_alphanumeric() || *c == '-')
                                .collect::<String>()
                                .to_lowercase()
                        })
                    });

                jobs.push(JobPost {
                    id,
                    site: Site::BDJobs,
                    job_url,
                    title,
                    company_name,
                    location,
                    is_remote: input.is_remote,
                    ..Default::default()
                });
            }

            // If we found jobs with this selector, don't try others
            if !jobs.is_empty() {
                break;
            }
        }

        // If no structured cards found, log the HTML structure for debugging
        if jobs.is_empty() {
            // Log top-level structure to help diagnose
            let body_sel = Selector::parse("body").unwrap();
            if let Some(body) = document.select(&body_sel).next() {
                let children: Vec<String> = body
                    .children()
                    .filter_map(|child| {
                        child.value().as_element().map(|e| {
                            let tag = e.name();
                            let id = e.attr("id").unwrap_or("");
                            let class = e.attr("class").unwrap_or("");
                            format!("<{} id=\"{}\" class=\"{}\">", tag, id, class)
                        })
                    })
                    .take(20)
                    .collect();
                warn!(
                    "BDJobs: no jobs found. Top-level HTML structure: {:?}",
                    children
                );
            }

            // Also try a very broad fallback: any anchor with "jobdetail" in href
            if let Ok(sel) = Selector::parse("a[href*='jobdetail'], a[href*='JobDetail']") {
                for a_elem in document.select(&sel) {
                    let text = a_elem.text().collect::<String>().trim().to_string();
                    let href = a_elem.value().attr("href").map(String::from);
                    if !text.is_empty() {
                        let job_url = href.map(|h| {
                            if h.starts_with("http") {
                                h
                            } else {
                                format!("{}/{}", BASE_URL, h.trim_start_matches('/'))
                            }
                        });
                        let id = job_url.as_deref().map(|u| {
                            u.split('/')
                                .rfind(|s| !s.is_empty())
                                .unwrap_or("unknown")
                                .to_string()
                        });
                        jobs.push(JobPost {
                            id,
                            site: Site::BDJobs,
                            job_url,
                            title: Some(text),
                            is_remote: input.is_remote,
                            ..Default::default()
                        });
                    }
                }
                if !jobs.is_empty() {
                    info!("BDJobs: found {} jobs via href fallback", jobs.len());
                }
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for BDJobsScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let urls = self.build_urls(input);
        let mut body = String::new();
        let mut last_error = None;

        for url in &urls {
            info!("BDJobs: trying {}", url);

            let result = self
                .client
                .get(url)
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
                .send()
                .await;

            match result {
                Ok(resp) if resp.status().is_success() => {
                    match resp.text().await {
                        Ok(text) if !text.is_empty() => {
                            info!("BDJobs: received {} bytes from {}", text.len(), url);
                            body = text;
                            break;
                        }
                        Ok(_) => {
                            info!("BDJobs: empty response from {}", url);
                            continue;
                        }
                        Err(e) => {
                            last_error = Some(format!("Failed to read response: {}", e));
                            continue;
                        }
                    }
                }
                Ok(resp) => {
                    info!("BDJobs: HTTP {} from {}", resp.status(), url);
                    last_error = Some(format!("HTTP {} from BDJobs", resp.status()));
                    continue;
                }
                Err(e) => {
                    info!("BDJobs: request failed for {}: {}", url, e);
                    last_error = Some(format!("HTTP request failed: {}", e));
                    continue;
                }
            }
        }

        if body.is_empty() {
            return Err(JobSpyError::BDJobs(
                last_error.unwrap_or_else(|| "All BDJobs URLs returned empty responses".to_string())
            ));
        }

        let all_jobs = self.parse_jobs(&body, input);

        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut deduped_jobs = Vec::new();

        for job in all_jobs {
            if deduped_jobs.len() >= input.results_wanted as usize {
                break;
            }
            if let Some(ref id) = job.id {
                if seen_ids.insert(id.clone()) {
                    deduped_jobs.push(job);
                }
            } else {
                deduped_jobs.push(job);
            }
        }

        // Browser fallback: BDJobs is an Angular SPA, HTTP often returns no job data
        if deduped_jobs.is_empty() {
            info!("BDJobs: no jobs from HTTP, falling back to headless browser");
            let term = input.search_term.as_deref().unwrap_or("").to_string();
            let input_clone = input.clone();
            let browser_result = tokio::task::spawn_blocking(move || {
                let browser = try_browser()?;
                let browser_url = format!(
                    "https://bdjobs.com/h/jobs/?txtsearch={}",
                    urlencoding::encode(&term)
                );
                browser.fetch_rendered_html(
                    &browser_url,
                    Some("a[href*=\"jobdetail\"], a[href*=\"JobDetail\"], div.serp-result, div.featured-job-circular, div[class*=\"job\"]"),
                    12, // Angular is very slow to render
                ).ok()
            }).await;

            if let Ok(Some(html)) = browser_result {
                let browser_jobs = self.parse_jobs(&html, &input_clone);
                info!("BDJobs: browser fallback found {} jobs", browser_jobs.len());
                for job in browser_jobs {
                    if deduped_jobs.len() >= input_clone.results_wanted as usize {
                        break;
                    }
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            deduped_jobs.push(job);
                        }
                    } else {
                        deduped_jobs.push(job);
                    }
                }
            }
        }

        info!("BDJobs: returning {} jobs", deduped_jobs.len());
        Ok(JobResponse { jobs: deduped_jobs })
    }
}
