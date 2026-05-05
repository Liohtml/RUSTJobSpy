use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;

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
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn build_url(&self, input: &ScraperInput) -> String {
        let term = input
            .search_term
            .as_deref()
            .unwrap_or("")
            .to_string();

        format!(
            "{}/jobsearch.asp?txtsearch={}",
            BASE_URL,
            urlencoding::encode(&term)
        )
    }

    fn parse_jobs(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Try multiple card selectors for BDJobs
        let card_sel =
            Selector::parse("div.job-list-item, div.norm_job, div[class*='job']").unwrap();
        let title_sel =
            Selector::parse("a.job-title-text, h2 a, a[class*='title']").unwrap();
        let company_sel =
            Selector::parse(".comp-name-text, span.comp-name, div.comp-name-text").unwrap();
        let location_sel =
            Selector::parse(".loction-text, span.loction-text, div.location").unwrap();
        let skills_sel = Selector::parse(".skills-text span, span.skill-tag").unwrap();

        for card in document.select(&card_sel) {
            let title_elem = card.select(&title_sel).next();
            let title = title_elem
                .map(|e| e.text().collect::<String>().trim().to_string());
            let href = title_elem.and_then(|e| e.value().attr("href"));

            // Skip if no title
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
                    country: Some(Country::Bangladesh),
                }
            });

            // Parse skills
            let skills: Vec<String> = card
                .select(&skills_sel)
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            let skills = if skills.is_empty() {
                None
            } else {
                Some(skills)
            };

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

            jobs.push(JobPost {
                id,
                site: Site::BDJobs,
                job_url,
                title,
                company_name,
                location,
                skills,
                is_remote: input.is_remote,
                ..Default::default()
            });
        }

        jobs
    }
}

#[async_trait]
impl Scraper for BDJobsScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let url = self.build_url(input);

        let resp = self
            .client
            .get(&url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await
            .map_err(|e| JobSpyError::BDJobs(format!("HTTP request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::BDJobs(format!(
                "HTTP {} from BDJobs",
                resp.status()
            )));
        }

        let body = resp
            .text()
            .await
            .map_err(|e| JobSpyError::BDJobs(format!("Failed to read response: {}", e)))?;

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
