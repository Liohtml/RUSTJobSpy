use std::sync::LazyLock;

use regex::Regex;

use crate::model::{Compensation, CompensationInterval, JobType, Site};

static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").unwrap()
});

static SALARY_RANGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\$\s*([\d,]+\.?\d*)\s*[kK]?\s*(?:[-–—to]+)\s*\$?\s*([\d,]+\.?\d*)\s*[kK]?\s*(?:per\s+|/|a\s+)?(hour|hr|year|yr|annual|month|week|daily|day)?"
    )
    .unwrap()
});

static SALARY_SINGLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\$\s*([\d,]+\.?\d*)\s*[kK]?\s*(?:per\s+|/|a\s+)(hour|hr|year|yr|annual|month|week|daily|day)"
    )
    .unwrap()
});

static SALARY_K_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\$\s*([\d,]+\.?\d*)\s*[kK]\s*/?\s*(yr|year|annual)?").unwrap()
});

pub fn extract_emails(text: &str) -> Vec<String> {
    EMAIL_RE
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect()
}

fn parse_interval(s: &str) -> CompensationInterval {
    match s.to_lowercase().as_str() {
        "hour" | "hr" | "hourly" => CompensationInterval::Hourly,
        "day" | "daily" => CompensationInterval::Daily,
        "week" | "weekly" => CompensationInterval::Weekly,
        "month" | "monthly" => CompensationInterval::Monthly,
        "year" | "yr" | "annual" | "yearly" => CompensationInterval::Yearly,
        _ => CompensationInterval::Yearly,
    }
}

pub fn parse_currency(s: &str) -> Option<f64> {
    let cleaned: String = s
        .trim()
        .trim_start_matches('$')
        .trim()
        .chars()
        .filter(|c| *c != ',')
        .collect();

    if cleaned.to_lowercase().ends_with('k') {
        let num_part = &cleaned[..cleaned.len() - 1];
        num_part.parse::<f64>().ok().map(|v| v * 1000.0)
    } else {
        cleaned.parse::<f64>().ok()
    }
}

pub fn extract_salary(text: &str) -> Option<(f64, f64, CompensationInterval)> {
    // Try range pattern first: "$25 - $35 per hour", "$100,000 - $150,000 a year"
    if let Some(caps) = SALARY_RANGE_RE.captures(text) {
        let min_str = caps.get(1).unwrap().as_str();
        let max_str = caps.get(2).unwrap().as_str();

        let mut min = parse_currency(&format!("${}", min_str))?;
        let mut max = parse_currency(&format!("${}", max_str))?;

        // Check if original text had K suffix for each
        let full_match = caps.get(0).unwrap().as_str();
        if full_match.contains('K') || full_match.contains('k') {
            // Check if the numbers are small enough to warrant K multiplier
            if min < 1000.0 {
                min *= 1000.0;
            }
            if max < 1000.0 {
                max *= 1000.0;
            }
        }

        let interval = caps
            .get(3)
            .map(|m| parse_interval(m.as_str()))
            .unwrap_or(CompensationInterval::Yearly);

        return Some((min, max, interval));
    }

    // Try single value with interval: "$25 per hour"
    if let Some(caps) = SALARY_SINGLE_RE.captures(text) {
        let amount_str = caps.get(1).unwrap().as_str();
        let amount = parse_currency(&format!("${}", amount_str))?;
        let interval = parse_interval(caps.get(2).unwrap().as_str());
        return Some((amount, amount, interval));
    }

    // Try K format: "$80K/yr"
    if let Some(caps) = SALARY_K_RE.captures(text) {
        let amount_str = caps.get(1).unwrap().as_str();
        let amount = parse_currency(&format!("${}k", amount_str))?;
        let interval = caps
            .get(2)
            .map(|m| parse_interval(m.as_str()))
            .unwrap_or(CompensationInterval::Yearly);
        return Some((amount, amount, interval));
    }

    None
}

pub fn convert_to_annual(comp: &Compensation) -> Compensation {
    let multiplier = match comp.interval.as_ref() {
        Some(CompensationInterval::Hourly) => 2080.0,
        Some(CompensationInterval::Daily) => 260.0,
        Some(CompensationInterval::Weekly) => 52.0,
        Some(CompensationInterval::Monthly) => 12.0,
        Some(CompensationInterval::Yearly) | None => 1.0,
    };

    Compensation {
        interval: Some(CompensationInterval::Yearly),
        min_amount: comp.min_amount.map(|v| v * multiplier),
        max_amount: comp.max_amount.map(|v| v * multiplier),
        currency: comp.currency.clone(),
    }
}

pub fn extract_job_type(description: &str) -> Vec<JobType> {
    let lower = description.to_lowercase();
    let mut types = Vec::new();

    if lower.contains("full-time")
        || lower.contains("full time")
        || lower.contains("fulltime")
        || lower.contains("tiempo completo")
        || lower.contains("vollzeit")
        || lower.contains("temps plein")
    {
        types.push(JobType::FullTime);
    }
    if lower.contains("part-time")
        || lower.contains("part time")
        || lower.contains("parttime")
        || lower.contains("tiempo parcial")
        || lower.contains("teilzeit")
        || lower.contains("temps partiel")
    {
        types.push(JobType::PartTime);
    }
    if lower.contains("contract")
        || lower.contains("contractor")
        || lower.contains("contrato")
        || lower.contains("vertrag")
    {
        types.push(JobType::Contract);
    }
    if lower.contains("temporary") || lower.contains("temp ") || lower.contains("temporal") {
        types.push(JobType::Temporary);
    }
    if lower.contains("internship")
        || lower.contains("intern ")
        || lower.contains("pasantia")
        || lower.contains("praktikum")
        || lower.contains("stage")
    {
        types.push(JobType::Internship);
    }
    if lower.contains("per diem") || lower.contains("per-diem") {
        types.push(JobType::PerDiem);
    }
    if lower.contains("nights") || lower.contains("night shift") {
        types.push(JobType::Nights);
    }
    if lower.contains("summer") {
        types.push(JobType::Summer);
    }
    if lower.contains("volunteer") || lower.contains("volunteering") {
        types.push(JobType::Volunteer);
    }

    types
}

pub fn html_to_markdown(html: &str) -> String {
    html2md::parse_html(html)
}

pub fn html_to_plain(html: &str) -> String {
    // Strip HTML tags and decode basic entities
    let mut result = String::with_capacity(html.len());
    let mut in_tag = false;

    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => result.push(ch),
            _ => {}
        }
    }

    // Decode common HTML entities
    result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

pub fn map_str_to_site(name: &str) -> Option<Site> {
    match name.to_lowercase().as_str() {
        "linkedin" => Some(Site::LinkedIn),
        "indeed" => Some(Site::Indeed),
        "ziprecruiter" | "zip_recruiter" => Some(Site::ZipRecruiter),
        "glassdoor" => Some(Site::Glassdoor),
        "google" => Some(Site::Google),
        "bayt" => Some(Site::Bayt),
        "naukri" => Some(Site::Naukri),
        "bdjobs" | "bd_jobs" => Some(Site::BDJobs),
        _ => None,
    }
}
