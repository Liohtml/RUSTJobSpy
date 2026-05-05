use async_trait::async_trait;
use chrono::NaiveDate;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::warn;

use crate::error::{JobSpyError, Result};
use crate::model::{DescriptionFormat, JobPost, JobType, Location, Site};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

const SEARCH_URL: &str =
    "https://www.linkedin.com/jobs-guest/jobs/api/seeMoreJobPostings/search";
const JOB_DETAIL_URL: &str = "https://www.linkedin.com/jobs-guest/jobs/api/jobPosting";

pub struct LinkedInScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl LinkedInScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Chrome134)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn job_type_code(jt: &JobType) -> Option<&'static str> {
        match jt {
            JobType::FullTime => Some("F"),
            JobType::PartTime => Some("P"),
            JobType::Contract => Some("C"),
            JobType::Temporary => Some("T"),
            JobType::Internship => Some("I"),
            JobType::Volunteer => Some("V"),
            _ => None,
        }
    }

    fn time_filter(hours: u32) -> &'static str {
        if hours <= 24 {
            "r86400"
        } else if hours <= 168 {
            "r604800"
        } else {
            "r2592000"
        }
    }

    fn build_params(&self, input: &ScraperInput, start: u32) -> Vec<(String, String)> {
        let mut params = Vec::new();

        if let Some(ref term) = input.search_term {
            params.push(("keywords".to_string(), term.clone()));
        }

        params.push(("start".to_string(), start.to_string()));

        if let Some(ref loc) = input.location {
            params.push(("location".to_string(), loc.clone()));
        }

        if input.distance > 0 {
            params.push(("distance".to_string(), input.distance.to_string()));
        }

        if let Some(hours) = input.hours_old {
            params.push(("f_TPR".to_string(), Self::time_filter(hours).to_string()));
        }

        if input.is_remote {
            params.push(("f_WT".to_string(), "2".to_string()));
        }

        if input.easy_apply == Some(true) {
            params.push(("f_AL".to_string(), "true".to_string()));
        }

        if let Some(ref jt) = input.job_type {
            if let Some(code) = Self::job_type_code(jt) {
                params.push(("f_JT".to_string(), code.to_string()));
            }
        }

        if let Some(ref company_ids) = input.linkedin_company_ids {
            let ids: Vec<String> = company_ids.iter().map(|id| id.to_string()).collect();
            params.push(("f_C".to_string(), ids.join(",")));
        }

        params
    }

    fn format_description(&self, html: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => html.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(html),
            DescriptionFormat::Plain => html_to_plain(html),
        }
    }

    fn extract_job_id(url: &str) -> Option<String> {
        // LinkedIn URLs contain job ID like /view/1234567890
        // or ?currentJobId=1234567890 or jobId in the path
        let url_lower = url.to_lowercase();
        if let Some(pos) = url_lower.find("/view/") {
            let after = &url[pos + 6..];
            let id: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !id.is_empty() {
                return Some(id);
            }
        }
        // Try extracting trailing number from URL path
        let path = url.split('?').next().unwrap_or(url);
        let segments: Vec<&str> = path.trim_end_matches('/').rsplit('/').collect();
        if let Some(seg) = segments.first() {
            // Extract trailing digits
            let id: String = seg.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
            if !id.is_empty() {
                return Some(id);
            }
        }
        None
    }

    fn parse_cards(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        let card_sel =
            Selector::parse("div.base-card, li.result-card, div.base-search-card").unwrap();
        let title_sel = Selector::parse("h3.base-search-card__title").unwrap();
        let company_sel = Selector::parse("h4.base-search-card__subtitle").unwrap();
        let company_link_sel = Selector::parse("h4.base-search-card__subtitle a").unwrap();
        let location_sel = Selector::parse("span.job-search-card__location").unwrap();
        let link_sel = Selector::parse("a.base-card__full-link").unwrap();
        let time_sel = Selector::parse("time[datetime]").unwrap();

        for card in document.select(&card_sel) {
            let title = card
                .select(&title_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let company_name = card
                .select(&company_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let company_url = card
                .select(&company_link_sel)
                .next()
                .and_then(|e| e.value().attr("href"))
                .map(|u| u.split('?').next().unwrap_or(u).to_string());

            let location_text = card
                .select(&location_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let job_url = card
                .select(&link_sel)
                .next()
                .and_then(|e| e.value().attr("href"))
                .map(|u| u.split('?').next().unwrap_or(u).to_string());

            let date_posted = card
                .select(&time_sel)
                .next()
                .and_then(|e| e.value().attr("datetime"))
                .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

            let job_id = job_url
                .as_deref()
                .and_then(Self::extract_job_id);

            let location = location_text.map(|loc_str| {
                // LinkedIn locations may use ", " or other separators; some have
                // "City, State, Country" or "City Metropolitan Area"
                let parts: Vec<&str> = loc_str.splitn(2, |c: char| c == ',' || c == '\u{2013}' || c == '-').collect();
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

            jobs.push(JobPost {
                id: job_id,
                site: Site::LinkedIn,
                job_url,
                title,
                company_name,
                company_url,
                location,
                date_posted,
                is_remote,
                ..Default::default()
            });
        }

        jobs
    }

    async fn fetch_description(
        &self,
        job_id: &str,
        format: &DescriptionFormat,
    ) -> Option<(String, Vec<String>, Vec<JobType>)> {
        let url = format!("{}/{}", JOB_DETAIL_URL, job_id);
        let resp = self
            .client
            .get(&url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }

        let body = resp.text().await.ok()?;
        let doc = Html::parse_document(&body);

        let desc_sel =
            Selector::parse("div.description__text, div.show-more-less-html__markup").ok()?;
        let desc_elem = doc.select(&desc_sel).next()?;
        let desc_html = desc_elem.inner_html();

        let description = self.format_description(&desc_html, format);
        let emails = extract_emails(&description);
        let job_types = extract_job_type(&description);

        Some((description, emails, job_types))
    }
}

#[async_trait]
impl Scraper for LinkedInScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut start: u32 = 0;
        let page_size: u32 = 25;

        loop {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }

            let params = self.build_params(input, start);

            let resp = self
                .client
                .get(SEARCH_URL)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                )
                .query(&params)
                .send()
                .await
                .map_err(|e| JobSpyError::LinkedIn(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                if resp.status().as_u16() == 429 {
                    warn!("LinkedIn rate limited, stopping pagination");
                    break;
                }
                return Err(JobSpyError::LinkedIn(format!(
                    "HTTP {} from LinkedIn",
                    resp.status()
                )));
            }

            let body = resp
                .text()
                .await
                .map_err(|e| JobSpyError::LinkedIn(format!("Failed to read response: {}", e)))?;

            let mut page_jobs = self.parse_cards(&body, input);

            if page_jobs.is_empty() {
                break;
            }

            for job in &mut page_jobs {
                if all_jobs.len() >= input.results_wanted as usize {
                    break;
                }

                let id = match &job.id {
                    Some(id) => id.clone(),
                    None => continue,
                };

                if !seen_ids.insert(id.clone()) {
                    continue;
                }

                // Optionally fetch full description
                if input.linkedin_fetch_description {
                    if let Some((desc, emails, job_types)) =
                        self.fetch_description(&id, &input.description_format).await
                    {
                        job.description = Some(desc);
                        job.emails = emails;
                        job.job_type = job_types;
                    }
                    // Rate limit delay
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }

                all_jobs.push(job.clone());
            }

            start += page_size;

            // Rate limit between pages
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        Ok(JobResponse { jobs: all_jobs })
    }
}
