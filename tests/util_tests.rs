use rustjobspy::model::{Compensation, CompensationInterval};
use rustjobspy::util::*;

#[test]
fn test_extract_emails() {
    let text = "Contact us at jobs@example.com or hr@company.org for details.";
    let emails = extract_emails(text);
    assert_eq!(emails.len(), 2);
    assert!(emails.contains(&"jobs@example.com".to_string()));
    assert!(emails.contains(&"hr@company.org".to_string()));
}

#[test]
fn test_extract_emails_empty() {
    let text = "No emails here, just plain text.";
    let emails = extract_emails(text);
    assert!(emails.is_empty());
}

#[test]
fn test_extract_salary_hourly() {
    let text = "Pay: $25 - $35 per hour";
    let result = extract_salary(text);
    assert!(result.is_some());
    let (min, max, interval) = result.unwrap();
    assert!((min - 25.0).abs() < 0.01);
    assert!((max - 35.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Hourly);
}

#[test]
fn test_extract_salary_yearly() {
    let text = "Salary: $100,000 - $150,000 a year";
    let result = extract_salary(text);
    assert!(result.is_some());
    let (min, max, interval) = result.unwrap();
    assert!((min - 100_000.0).abs() < 0.01);
    assert!((max - 150_000.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Yearly);
}

#[test]
fn test_extract_salary_single() {
    let text = "Starting at $25 per hour";
    let result = extract_salary(text);
    assert!(result.is_some());
    let (min, max, interval) = result.unwrap();
    assert!((min - 25.0).abs() < 0.01);
    assert!((max - 25.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Hourly);
}

#[test]
fn test_extract_salary_none() {
    let text = "Competitive salary offered";
    let result = extract_salary(text);
    assert!(result.is_none());
}

#[test]
fn test_convert_to_annual() {
    let comp = Compensation {
        interval: Some(CompensationInterval::Hourly),
        min_amount: Some(25.0),
        max_amount: Some(35.0),
        currency: Some("USD".to_string()),
    };
    let annual = convert_to_annual(&comp);
    assert_eq!(annual.interval, Some(CompensationInterval::Yearly));
    assert!((annual.min_amount.unwrap() - 52_000.0).abs() < 0.01);
    assert!((annual.max_amount.unwrap() - 72_800.0).abs() < 0.01);
    assert_eq!(annual.currency.as_deref(), Some("USD"));
}

#[test]
fn test_convert_to_annual_monthly() {
    let comp = Compensation {
        interval: Some(CompensationInterval::Monthly),
        min_amount: Some(5000.0),
        max_amount: Some(7000.0),
        currency: None,
    };
    let annual = convert_to_annual(&comp);
    assert!((annual.min_amount.unwrap() - 60_000.0).abs() < 0.01);
    assert!((annual.max_amount.unwrap() - 84_000.0).abs() < 0.01);
}

#[test]
fn test_extract_job_type_from_description() {
    let desc = "This is a full-time position with benefits.";
    let types = extract_job_type(desc);
    assert_eq!(types.len(), 1);
    assert!(types.contains(&rustjobspy::model::JobType::FullTime));
}

#[test]
fn test_extract_job_type_multiple() {
    let desc = "Part-time contract position. Could become full-time.";
    let types = extract_job_type(desc);
    assert!(types.contains(&rustjobspy::model::JobType::FullTime));
    assert!(types.contains(&rustjobspy::model::JobType::PartTime));
    assert!(types.contains(&rustjobspy::model::JobType::Contract));
}

#[test]
fn test_currency_parser() {
    assert!((parse_currency("$1,234.56").unwrap() - 1234.56).abs() < 0.01);
    assert!((parse_currency("$80K").unwrap() - 80_000.0).abs() < 0.01);
    assert!((parse_currency("$100,000").unwrap() - 100_000.0).abs() < 0.01);
}

#[test]
fn test_html_to_markdown() {
    let html = "<h1>Title</h1><p>Hello <b>world</b></p>";
    let md = html_to_markdown(html);
    assert!(md.contains("Title"));
    assert!(md.contains("world"));
}
