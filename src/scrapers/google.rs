use async_trait::async_trait;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use std::collections::HashSet;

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
            "https://www.google.com/search?q={}&ibp=htl;jobs",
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

    fn parse_jobs(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Google Jobs uses various selectors - try multiple approaches
        let card_sel = Selector::parse("div.iFjolb, li.iFjolb, div[data-ved]").unwrap();
        let title_sel = Selector::parse("div.BjJfJf, h2.BjJfJf").unwrap();
        let company_sel = Selector::parse("div.vNEEBe").unwrap();
        let location_sel = Selector::parse("div.Qk80Jf").unwrap();
        let desc_sel = Selector::parse("div.YgLbBe, span.HBvzbc").unwrap();

        for card in document.select(&card_sel) {
            let title = card
                .select(&title_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            // Skip if no title found
            if title.is_none() || title.as_deref() == Some("") {
                continue;
            }

            let company_name = card
                .select(&company_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location_text = card
                .select(&location_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let description_html = card
                .select(&desc_sel)
                .next()
                .map(|e| e.inner_html());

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

            // Generate a simple ID from title + company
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
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            )
            .header("Accept-Language", "en-US,en;q=0.9")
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

        Ok(JobResponse { jobs: all_jobs })
    }
}
