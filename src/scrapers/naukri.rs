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
    Compensation, CompensationInterval, Country, DescriptionFormat, JobPost, JobType, Location,
    Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

pub struct NaukriScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl NaukriScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Chrome126)
            .timeout(std::time::Duration::from_secs(30))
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

    fn build_url(&self, input: &ScraperInput, page: u32) -> String {
        let term = input.search_term.as_deref().unwrap_or("jobs");
        let slug = term.replace(' ', "-");

        let mut url = format!(
            "https://www.naukri.com/{}-jobs?k={}&pageNo={}",
            urlencoding::encode(&slug),
            urlencoding::encode(term),
            page
        );

        if let Some(ref loc) = input.location {
            url.push_str(&format!("&l={}", urlencoding::encode(loc)));
        }

        if let Some(ref jt) = input.job_type {
            if let Some(param) = Self::job_type_param(jt) {
                url.push_str(&format!("&jobType={}", param));
            }
        }

        if input.is_remote {
            url.push_str("&wfhType=2");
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

    fn parse_salary(label: &str) -> Option<Compensation> {
        let label = label.trim();
        if label.is_empty()
            || label.to_lowercase().contains("not disclosed")
            || label.to_lowercase().contains("not mentioned")
        {
            return None;
        }

        let parts: Vec<&str> = label.split_whitespace().collect();
        if parts.is_empty() {
            return None;
        }

        let range_str = parts[0];
        let range_parts: Vec<&str> = range_str.split('-').collect();
        if range_parts.len() == 2 {
            let min = range_parts[0].parse::<f64>().ok();
            let max = range_parts[1].parse::<f64>().ok();

            let multiplier = if label.to_lowercase().contains("lac")
                || label.to_lowercase().contains("lakh")
            {
                100_000.0
            } else if label.to_lowercase().contains("cr") {
                10_000_000.0
            } else {
                1.0
            };

            if min.is_some() || max.is_some() {
                return Some(Compensation {
                    interval: Some(CompensationInterval::Yearly),
                    min_amount: min.map(|v| v * multiplier),
                    max_amount: max.map(|v| v * multiplier),
                    currency: Some("INR".to_string()),
                });
            }
        }

        None
    }

    /// Try to extract job data from embedded JSON in script tags (Next.js SSR pattern)
    fn parse_jobs_from_json(&self, html_str: &str, input: &ScraperInput) -> Vec<JobPost> {
        let mut jobs = Vec::new();

        // Strategy 1: Look for __NEXT_DATA__ script tag
        if let Some(start) = html_str.find("__NEXT_DATA__") {
            if let Some(json_start) = html_str[start..].find('{') {
                let json_region = &html_str[start + json_start..];
                if let Some(end) = find_matching_brace(json_region) {
                    let json_str = &json_region[..=end];
                    if let Ok(data) = serde_json::from_str::<Value>(json_str) {
                        // Navigate to job results in Next.js data
                        let job_details = data
                            .pointer("/props/pageProps/initialState/searchResult/jobDetails")
                            .or_else(|| data.pointer("/props/pageProps/jobDetails"))
                            .or_else(|| data.pointer("/props/pageProps/data/jobDetails"))
                            .and_then(|v| v.as_array());

                        if let Some(details) = job_details {
                            info!("Naukri: found {} jobs in __NEXT_DATA__", details.len());
                            for detail in details {
                                if let Some(job) = self.parse_job_from_json(detail, input) {
                                    jobs.push(job);
                                }
                            }
                            return jobs;
                        }
                    }
                }
            }
        }

        // Strategy 2: Look for any script tag containing jobDetails JSON array
        let document = Html::parse_document(html_str);
        let script_sel = Selector::parse("script").unwrap();

        for script in document.select(&script_sel) {
            let text = script.text().collect::<String>();
            if text.contains("jobDetails") || text.contains("jobId") {
                // Try to find a JSON object in the script
                if let Some(start) = text.find('{') {
                    let json_region = &text[start..];
                    if let Some(end) = find_matching_brace(json_region) {
                        let json_str = &json_region[..=end];
                        if let Ok(data) = serde_json::from_str::<Value>(json_str) {
                            // Try multiple paths
                            let job_details = data.get("jobDetails")
                                .or_else(|| data.pointer("/searchResult/jobDetails"))
                                .or_else(|| data.pointer("/initialState/searchResult/jobDetails"))
                                .and_then(|v| v.as_array());

                            if let Some(details) = job_details {
                                info!("Naukri: found {} jobs in script tag JSON", details.len());
                                for detail in details {
                                    if let Some(job) = self.parse_job_from_json(detail, input) {
                                        jobs.push(job);
                                    }
                                }
                                if !jobs.is_empty() {
                                    return jobs;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Strategy 3: Fall back to HTML CSS selectors
        jobs = self.parse_jobs_from_css(&document, input);

        jobs
    }

    fn parse_job_from_json(&self, detail: &Value, input: &ScraperInput) -> Option<JobPost> {
        let job_id = detail
            .get("jobId")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let title = detail
            .get("title")
            .and_then(|v| v.as_str())
            .map(String::from);

        let company_name = detail
            .get("companyName")
            .and_then(|v| v.as_str())
            .map(String::from);

        let job_url = detail
            .get("jdURL")
            .and_then(|v| v.as_str())
            .map(|u| {
                if u.starts_with("http") {
                    u.to_string()
                } else {
                    format!("https://www.naukri.com{}", u)
                }
            });

        let desc_html = detail
            .get("jobDescription")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let description = if desc_html.is_empty() {
            None
        } else {
            Some(self.format_description(desc_html, &input.description_format))
        };

        let emails = description
            .as_deref()
            .map(extract_emails)
            .unwrap_or_default();

        let job_type_from_desc = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        // Parse placeholders for location and salary
        let mut location_str: Option<String> = None;
        let mut compensation: Option<Compensation> = None;

        if let Some(placeholders) = detail.get("placeholders").and_then(|p| p.as_array()) {
            for ph in placeholders {
                let ph_type = ph.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let label = ph.get("label").and_then(|v| v.as_str()).unwrap_or("");
                match ph_type {
                    "location" => location_str = Some(label.to_string()),
                    "salary" => compensation = Self::parse_salary(label),
                    _ => {}
                }
            }
        }

        let location = location_str.map(|loc_str| {
            let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
            Location {
                city: parts.first().map(|s| s.trim().to_string()),
                state: parts.get(1).map(|s| s.trim().to_string()),
                country: Some(Country::India),
            }
        });

        let skills = detail
            .get("tagsAndSkills")
            .and_then(|v| v.as_str())
            .map(|s| {
                s.split(',')
                    .map(|skill| skill.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<String>>()
            })
            .filter(|v| !v.is_empty());

        let experience_range = detail
            .get("experienceText")
            .and_then(|v| v.as_str())
            .map(String::from);

        let (company_rating, company_reviews_count) = detail
            .get("ambitionBoxData")
            .map(|ab| {
                let rating = ab.get("Rating").and_then(|v| v.as_f64());
                let reviews = ab.get("ReviewsCount").and_then(|v| v.as_u64());
                (rating, reviews)
            })
            .unwrap_or((None, None));

        let vacancy_count = detail
            .get("vacancy")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);

        let wfh_type = detail
            .get("wfhType")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let is_remote = wfh_type
            .as_deref()
            .map(|w| w == "2" || w.to_lowercase().contains("remote"))
            .unwrap_or(false)
            || input.is_remote;

        let date_posted = detail
            .get("createdDate")
            .and_then(|v| v.as_str())
            .and_then(|s| {
                NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(s, "%d-%m-%Y"))
                    .ok()
            });

        Some(JobPost {
            id: job_id,
            site: Site::Naukri,
            job_url,
            title,
            company_name,
            location,
            description,
            job_type: job_type_from_desc,
            compensation,
            date_posted,
            emails,
            is_remote,
            skills,
            experience_range,
            company_rating,
            company_reviews_count,
            vacancy_count,
            work_from_home_type: wfh_type,
            ..Default::default()
        })
    }

    /// Attempt to use Naukri's JSON API directly
    async fn try_api(&self, input: &ScraperInput) -> Result<JobResponse> {
        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }

            let mut params = vec![
                ("noOfResults".to_string(), "20".to_string()),
                ("urlType".to_string(), "search_by_keyword".to_string()),
                ("searchType".to_string(), "adv".to_string()),
                ("pageNo".to_string(), page.to_string()),
            ];
            if let Some(ref term) = input.search_term {
                params.push(("keyword".to_string(), term.clone()));
            }
            if let Some(ref loc) = input.location {
                params.push(("location".to_string(), loc.clone()));
            }
            if input.is_remote {
                params.push(("wfhType".to_string(), "2".to_string()));
            }
            if let Some(ref jt) = input.job_type {
                if let Some(param) = Self::job_type_param(jt) {
                    params.push(("jobType".to_string(), param.to_string()));
                }
            }

            let resp = self
                .client
                .get("https://www.naukri.com/jobapi/v3/search")
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                .header("Accept", "application/json")
                .header("Accept-Language", "en-US,en;q=0.9")
                .header("Accept-Encoding", "gzip, deflate, br")
                .header("appid", "109")
                .header("systemid", "Naukri")
                .header("gid", "LOCATION,INDUSTRY,EDUCATION,FAREA_ROLE")
                .header("sec-ch-ua", "\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"")
                .header("sec-ch-ua-mobile", "?0")
                .header("sec-ch-ua-platform", "\"Windows\"")
                .header("sec-fetch-dest", "empty")
                .header("sec-fetch-mode", "cors")
                .header("sec-fetch-site", "same-origin")
                .header("Referer", "https://www.naukri.com/")
                .header("Cache-Control", "max-age=0")
                .query(&params)
                .send()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("API HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                return Err(JobSpyError::Naukri(format!("API returned HTTP {}", resp.status())));
            }

            let body: Value = resp
                .json()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("API JSON parse failed: {}", e)))?;

            let details = match body.get("jobDetails").and_then(|j| j.as_array()) {
                Some(d) if !d.is_empty() => d,
                _ => break,
            };

            for detail in details {
                if all_jobs.len() >= input.results_wanted as usize {
                    break;
                }
                if let Some(job) = self.parse_job_from_json(detail, input) {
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
        }

        Ok(JobResponse { jobs: all_jobs })
    }

    fn parse_jobs_from_css(&self, document: &Html, input: &ScraperInput) -> Vec<JobPost> {
        let mut jobs = Vec::new();

        let card_sel = Selector::parse(
            "div.srp-jobtuple-wrapper, article.jobTuple, div.jobTupleHeader, div[class*='jobTuple']"
        ).unwrap();
        let title_sel = Selector::parse("a.title, a.cust-job-tuple, h2 a, a[class*='title']").unwrap();
        let company_sel = Selector::parse("a.comp-name, span.comp-dtls-wrap a, a[class*='comp-name'], span.comp-name").unwrap();
        let location_sel = Selector::parse("span.locWdth, span.loc-wrap span, span.loc span, span[class*='loc'] span").unwrap();
        let exp_sel = Selector::parse("span.exp-wrap span, span.expwdth, span.exp span, li.experience span").unwrap();
        let salary_sel = Selector::parse("span.sal-wrap span, span.salwdth, span.sal span, li.salary span").unwrap();
        let skills_sel = Selector::parse("ul.tags-gt li, span.tag-li, ul.tags li, li.dot-gt span").unwrap();

        for card in document.select(&card_sel) {
            let title_a = card.select(&title_sel).next();
            let title = title_a
                .map(|a| a.text().collect::<String>().trim().to_string())
                .filter(|t| !t.is_empty());

            if title.is_none() {
                continue;
            }

            let job_url = title_a
                .and_then(|a| a.value().attr("href"))
                .map(|href| {
                    if href.starts_with("http") {
                        href.to_string()
                    } else {
                        format!("https://www.naukri.com{}", href)
                    }
                });

            let company_name = card
                .select(&company_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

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
                    country: Some(Country::India),
                }
            });

            let experience_range = card
                .select(&exp_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let salary_text = card
                .select(&salary_sel)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());
            let compensation = salary_text.as_deref().and_then(Self::parse_salary);

            let skills: Vec<String> = card
                .select(&skills_sel)
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let skills = if skills.is_empty() { None } else { Some(skills) };

            let id = job_url.as_deref()
                .and_then(|u| u.split('/').last().and_then(|s| s.split('?').next()).map(String::from))
                .filter(|s| !s.is_empty());

            jobs.push(JobPost {
                id,
                site: Site::Naukri,
                job_url,
                title,
                company_name,
                location,
                compensation,
                skills,
                experience_range,
                is_remote: input.is_remote,
                ..Default::default()
            });
        }

        jobs
    }
}

/// Find the index of the closing brace matching the opening brace at position 0
fn find_matching_brace(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape_next = false;

    for (i, c) in s.char_indices() {
        if escape_next {
            escape_next = false;
            continue;
        }
        if c == '\\' && in_string {
            escape_next = true;
            continue;
        }
        if c == '"' {
            in_string = !in_string;
            continue;
        }
        if in_string {
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

#[async_trait]
impl Scraper for NaukriScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        // Try the JSON API first (may work from some networks/IPs)
        match self.try_api(input).await {
            Ok(resp) if !resp.jobs.is_empty() => {
                info!("Naukri: API returned {} jobs", resp.jobs.len());
                return Ok(resp);
            }
            Ok(_) => info!("Naukri: API returned 0 jobs, falling back to HTML scraping"),
            Err(e) => info!("Naukri: API failed ({}), falling back to HTML scraping", e),
        }

        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }

            let url = self.build_url(input, page);
            info!("Naukri: fetching {}", url);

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
                .header("Referer", "https://www.naukri.com/")
                .send()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                warn!("Naukri returned HTTP {}", resp.status());
                if all_jobs.is_empty() {
                    return Err(JobSpyError::Naukri(format!(
                        "HTTP {} from Naukri",
                        resp.status()
                    )));
                }
                break;
            }

            let body = resp
                .text()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("Failed to read response: {}", e)))?;

            info!("Naukri: received {} bytes of HTML", body.len());

            let page_jobs = self.parse_jobs_from_json(&body, input);

            if page_jobs.is_empty() {
                info!("Naukri: no jobs found on page {}", page);
                break;
            }

            let mut new_count = 0;
            for job in page_jobs {
                if all_jobs.len() >= input.results_wanted as usize {
                    break;
                }
                if let Some(ref id) = job.id {
                    if seen_ids.insert(id.clone()) {
                        all_jobs.push(job);
                        new_count += 1;
                    }
                } else {
                    all_jobs.push(job);
                    new_count += 1;
                }
            }

            if new_count == 0 {
                break;
            }

            page += 1;
        }

        // Browser fallback: if no jobs found via HTTP or HTML, try headless Chrome
        if all_jobs.is_empty() {
            info!("Naukri: no jobs found, falling back to headless browser");
            let browser_url = self.build_url(input, 1);
            let input_clone = input.clone();
            let browser_result = tokio::task::spawn_blocking(move || {
                let browser = try_browser()?;
                browser.fetch_rendered_html(
                    &browser_url,
                    Some("article.jobTuple, div.srp-jobtuple-wrapper"),
                    5,
                ).ok()
            }).await;

            if let Ok(Some(html)) = browser_result {
                let page_jobs = self.parse_jobs_from_json(&html, &input_clone);
                info!("Naukri: browser fallback found {} jobs", page_jobs.len());
                for job in page_jobs {
                    if all_jobs.len() >= input_clone.results_wanted as usize {
                        break;
                    }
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

        info!("Naukri: found {} jobs total", all_jobs.len());
        Ok(JobResponse { jobs: all_jobs })
    }
}
