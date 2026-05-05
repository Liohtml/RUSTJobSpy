use async_trait::async_trait;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use std::collections::HashSet;

use crate::error::{JobSpyError, Result};
use crate::model::{JobPost, Location, Site};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};

const BASE_URL: &str = "https://www.bayt.com";

pub struct BaytScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl BaytScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Edge134)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn build_url(&self, input: &ScraperInput) -> String {
        let term = input
            .search_term
            .as_deref()
            .unwrap_or("jobs")
            .replace(' ', "-")
            .to_lowercase();

        format!("{}/en/international/jobs/{}-jobs/", BASE_URL, term)
    }

    fn parse_jobs(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Try multiple card selectors for Bayt
        let card_sel =
            Selector::parse("li[data-js-job], div.has-hidden-info, div[data-job-id]").unwrap();
        let title_link_sel = Selector::parse("h2 a, h3 a, a.job-title").unwrap();
        let company_sel = Selector::parse(".t-default, .company-name, span.t-default").unwrap();
        let location_sel = Selector::parse(".jb-loc, .location, span.jb-loc").unwrap();

        for card in document.select(&card_sel) {
            let title_link = card.select(&title_link_sel).next();
            let title = title_link
                .map(|e| e.text().collect::<String>().trim().to_string());
            let href = title_link.and_then(|e| e.value().attr("href"));

            let job_url = href.map(|h| {
                if h.starts_with("http") {
                    h.to_string()
                } else {
                    format!("{}{}", BASE_URL, h)
                }
            });

            let company_name = card
                .select(&company_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location_text = card
                .select(&location_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location = location_text.map(|loc_str| {
                let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
                Location {
                    city: parts.first().map(|s| s.trim().to_string()),
                    state: parts.get(1).map(|s| s.trim().to_string()),
                    country: input.country.clone(),
                }
            });

            // Generate ID from URL or title
            let id = job_url
                .as_deref()
                .map(|u| {
                    u.split('/').rfind(|s| !s.is_empty())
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

            let is_remote = location
                .as_ref()
                .and_then(|l| l.city.as_deref())
                .map(|c| c.to_lowercase().contains("remote"))
                .unwrap_or(false)
                || input.is_remote;

            if title.is_some() {
                jobs.push(JobPost {
                    id,
                    site: Site::Bayt,
                    job_url,
                    title,
                    company_name,
                    location,
                    is_remote,
                    ..Default::default()
                });
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for BaytScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let url = self.build_url(input);

        let resp = self
            .client
            .get(&url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .header("Accept", "text/html,application/xhtml+xml")
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await
            .map_err(|e| JobSpyError::Bayt(format!("HTTP request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::Bayt(format!(
                "HTTP {} from Bayt",
                resp.status()
            )));
        }

        let body = resp
            .text()
            .await
            .map_err(|e| JobSpyError::Bayt(format!("Failed to read response: {}", e)))?;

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

        Ok(JobResponse { jobs: deduped_jobs })
    }
}
