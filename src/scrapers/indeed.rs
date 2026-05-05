use async_trait::async_trait;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::{
    Compensation, CompensationInterval, Country, JobPost, JobType, Location, Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};

pub struct IndeedScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl IndeedScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Chrome136)
            .timeout(std::time::Duration::from_secs(30))
            .cookie_store(true)
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn job_type_param(jt: &JobType) -> Option<&'static str> {
        match jt {
            JobType::FullTime => Some("fulltime"),
            JobType::PartTime => Some("parttime"),
            JobType::Contract => Some("contract"),
            JobType::Temporary => Some("temporary"),
            JobType::Internship => Some("internship"),
            _ => None,
        }
    }

    fn build_url(&self, input: &ScraperInput, offset: u32, domain: &str) -> String {
        let term = input.search_term.as_deref().unwrap_or("");
        let location = input.location.as_deref().unwrap_or("");

        let base = if domain == "com" {
            "https://www.indeed.com".to_string()
        } else {
            format!("https://{}.indeed.com", domain)
        };

        let mut url = format!(
            "{}/jobs?q={}&l={}&start={}&radius={}",
            base,
            urlencoding::encode(term),
            urlencoding::encode(location),
            offset,
            input.distance
        );

        // Date filter: convert hours to days
        if let Some(hours) = input.hours_old {
            let days = (hours / 24).max(1);
            url.push_str(&format!("&fromage={}", days));
        }

        // Job type
        if let Some(ref jt) = input.job_type {
            if let Some(param) = Self::job_type_param(jt) {
                url.push_str(&format!("&jt={}", param));
            }
        }

        // Remote
        if input.is_remote {
            url.push_str("&remotejob=032b3046-06a3-4876-8dfd-474eb5e7ed11");
        }

        // Easy apply
        if input.easy_apply == Some(true) {
            url.push_str("&sc=0kf:attr(DSQF7)");
        }

        url
    }

    fn parse_salary_text(text: &str) -> Option<Compensation> {
        // Try to parse salary strings like "$50,000 - $70,000 a year", "$25 - $35 an hour"
        let text = text.trim();
        if text.is_empty() {
            return None;
        }

        let interval = if text.to_lowercase().contains("hour") {
            CompensationInterval::Hourly
        } else if text.to_lowercase().contains("day") {
            CompensationInterval::Daily
        } else if text.to_lowercase().contains("week") {
            CompensationInterval::Weekly
        } else if text.to_lowercase().contains("month") {
            CompensationInterval::Monthly
        } else {
            CompensationInterval::Yearly
        };

        // Extract numbers: remove $, commas, K suffix
        let numbers: Vec<f64> = text
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .filter_map(|s| {
                let cleaned = s.replace(',', "");
                cleaned.parse::<f64>().ok()
            })
            .collect();

        if numbers.is_empty() {
            return None;
        }

        let (min, max) = if numbers.len() >= 2 {
            (Some(numbers[0]), Some(numbers[1]))
        } else {
            (Some(numbers[0]), None)
        };

        Some(Compensation {
            interval: Some(interval),
            min_amount: min,
            max_amount: max,
            currency: Some("USD".to_string()),
        })
    }

    fn parse_jobs_from_html(&self, html_str: &str, input: &ScraperInput, domain: &str) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        // Try multiple selectors for job cards
        let card_sel = Selector::parse("div.job_seen_beacon, div.cardOutline, div.result, div.jobsearch-ResultsList div[data-jk]").unwrap();
        let title_sel = Selector::parse("h2.jobTitle a, h2 a.jcs-JobTitle").unwrap();
        let title_span_sel = Selector::parse("span[title], span").unwrap();
        let company_sel = Selector::parse("span[data-testid=\"company-name\"], span.css-1h7lukg, span.companyName, div.company_location span.css-1h7lukg").unwrap();
        let location_sel = Selector::parse("div[data-testid=\"text-location\"], div.css-1restlb, div.companyLocation, span.companyLocation").unwrap();
        let salary_sel = Selector::parse("div.salary-snippet-container, div[data-testid=\"attribute_snippet_testid\"], div.salaryOnly, span.estimated-salary, div.metadata.salary-snippet-container, td.resultContent div.salary-snippet-container").unwrap();
        let date_sel = Selector::parse("span.date, span[data-testid=\"myJobsStateDate\"]").unwrap();

        for card in document.select(&card_sel) {
            // Extract job key from data-jk attribute (check card and parents)
            let job_key = card.value().attr("data-jk")
                .or_else(|| {
                    // Try to find data-jk on ancestor or child elements
                    card.select(&Selector::parse("[data-jk]").unwrap())
                        .next()
                        .and_then(|e| e.value().attr("data-jk"))
                })
                .map(String::from);

            // Title
            let title_a = card.select(&title_sel).next();
            let title = title_a
                .and_then(|a| {
                    // Try span with title attribute first
                    a.select(&title_span_sel)
                        .next()
                        .map(|span| span.text().collect::<String>().trim().to_string())
                })
                .or_else(|| {
                    title_a.map(|a| a.text().collect::<String>().trim().to_string())
                })
                .filter(|t| !t.is_empty());

            if title.is_none() {
                continue;
            }

            // Job URL from the title link
            let job_url = title_a
                .and_then(|a| a.value().attr("href"))
                .map(|href| {
                    if href.starts_with("http") {
                        href.to_string()
                    } else if let Some(jk) = &job_key {
                        let base = if domain == "com" {
                            "https://www.indeed.com".to_string()
                        } else {
                            format!("https://{}.indeed.com", domain)
                        };
                        format!("{}/viewjob?jk={}", base, jk)
                    } else {
                        let base = if domain == "com" {
                            "https://www.indeed.com".to_string()
                        } else {
                            format!("https://{}.indeed.com", domain)
                        };
                        format!("{}{}", base, href)
                    }
                })
                .or_else(|| {
                    job_key.as_ref().map(|jk| {
                        let base = if domain == "com" {
                            "https://www.indeed.com".to_string()
                        } else {
                            format!("https://{}.indeed.com", domain)
                        };
                        format!("{}/viewjob?jk={}", base, jk)
                    })
                });

            // Company
            let company_name = card
                .select(&company_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            // Location
            let location_text = card
                .select(&location_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let location = location_text.map(|loc_str| {
                let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
                Location {
                    city: parts.first().map(|s| s.trim().to_string()),
                    state: parts.get(1).map(|s| s.trim().to_string()),
                    country: input.country.clone(),
                }
            });

            // Salary
            let salary_text = card
                .select(&salary_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());
            let compensation = salary_text.as_deref().and_then(Self::parse_salary_text);

            // Date
            let _date_text = card
                .select(&date_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            // Use job_key as ID, or generate from URL
            let id = job_key.or_else(|| {
                job_url.as_deref().and_then(|u| {
                    u.split("jk=").nth(1).map(|s| s.split('&').next().unwrap_or(s).to_string())
                })
            });

            jobs.push(JobPost {
                id,
                site: Site::Indeed,
                job_url,
                title,
                company_name,
                location,
                compensation,
                is_remote: input.is_remote,
                ..Default::default()
            });
        }

        jobs
    }
}

#[async_trait]
impl Scraper for IndeedScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let country = input.country.as_ref().unwrap_or(&Country::USA);
        let domain = country.indeed_domain();

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut offset: u32 = 0;

        // Visit indeed.com first to establish cookies
        let init_url = if domain == "com" {
            "https://www.indeed.com/".to_string()
        } else {
            format!("https://{}.indeed.com/", domain)
        };
        let _ = self
            .client
            .get(&init_url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            )
            .send()
            .await;

        loop {
            if jobs.len() >= input.results_wanted as usize {
                break;
            }

            let url = self.build_url(input, offset, domain);
            info!("Indeed: fetching {}", url);

            let resp = self
                .client
                .get(&url)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
                )
                .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
                .header("Accept-Language", "en-US,en;q=0.9")
                .header("Referer", &init_url)
                .send()
                .await
                .map_err(|e| JobSpyError::Indeed(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                warn!("Indeed returned HTTP {}", resp.status());
                if jobs.is_empty() {
                    return Err(JobSpyError::Indeed(format!(
                        "HTTP {} from Indeed",
                        resp.status()
                    )));
                }
                break;
            }

            let body = resp
                .text()
                .await
                .map_err(|e| JobSpyError::Indeed(format!("Failed to read response: {}", e)))?;

            let page_jobs = self.parse_jobs_from_html(&body, input, domain);

            if page_jobs.is_empty() {
                info!("Indeed: no jobs found on page at offset {}", offset);
                break;
            }

            let mut new_count = 0;
            for job in page_jobs {
                if jobs.len() >= input.results_wanted as usize {
                    break;
                }
                if let Some(ref id) = job.id {
                    if seen_ids.insert(id.clone()) {
                        jobs.push(job);
                        new_count += 1;
                    }
                } else {
                    jobs.push(job);
                    new_count += 1;
                }
            }

            if new_count == 0 {
                break;
            }

            offset += 10; // Indeed paginates by 10
        }

        info!("Indeed: found {} jobs total", jobs.len());
        Ok(JobResponse { jobs })
    }
}
