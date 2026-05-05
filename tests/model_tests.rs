use std::str::FromStr;

use rustjobspy::model::*;

#[test]
fn test_site_display() {
    assert_eq!(Site::Indeed.to_string(), "indeed");
    assert_eq!(Site::LinkedIn.to_string(), "linked_in");
    assert_eq!(Site::ZipRecruiter.to_string(), "zip_recruiter");
    assert_eq!(Site::BDJobs.to_string(), "bd_jobs");
}

#[test]
fn test_site_from_str() {
    assert_eq!(Site::from_str("indeed").unwrap(), Site::Indeed);
    assert_eq!(Site::from_str("linked_in").unwrap(), Site::LinkedIn);
    assert_eq!(Site::from_str("zip_recruiter").unwrap(), Site::ZipRecruiter);
}

#[test]
fn test_job_type_display() {
    assert_eq!(JobType::FullTime.to_string(), "fulltime");
    assert_eq!(JobType::PartTime.to_string(), "parttime");
    assert_eq!(JobType::Contract.to_string(), "contract");
    assert_eq!(JobType::Internship.to_string(), "internship");
}

#[test]
fn test_compensation_interval_display() {
    assert_eq!(CompensationInterval::Yearly.to_string(), "yearly");
    assert_eq!(CompensationInterval::Hourly.to_string(), "hourly");
    assert_eq!(CompensationInterval::Monthly.to_string(), "monthly");
}

#[test]
fn test_description_format_default() {
    let fmt = DescriptionFormat::default();
    assert_eq!(fmt, DescriptionFormat::Markdown);
}

#[test]
fn test_country_indeed_domain() {
    assert_eq!(Country::USA.indeed_domain(), "com");
    assert_eq!(Country::UK.indeed_domain(), "co.uk");
    assert_eq!(Country::Canada.indeed_domain(), "ca");
    assert_eq!(Country::India.indeed_domain(), "co.in");
    assert_eq!(Country::Germany.indeed_domain(), "de");
    assert_eq!(Country::Australia.indeed_domain(), "com.au");
    assert_eq!(Country::Singapore.indeed_domain(), "sg");
}

#[test]
fn test_country_glassdoor_domain() {
    assert_eq!(Country::USA.glassdoor_domain(), "www.glassdoor.com");
    assert_eq!(Country::UK.glassdoor_domain(), "www.glassdoor.co.uk");
    assert_eq!(Country::Canada.glassdoor_domain(), "www.glassdoor.ca");
    assert_eq!(Country::India.glassdoor_domain(), "www.glassdoor.co.in");
    assert_eq!(Country::Singapore.glassdoor_domain(), "www.glassdoor.sg");
    // Countries without specific glassdoor domain default to .com
    assert_eq!(Country::Germany.glassdoor_domain(), "www.glassdoor.com");
}

#[test]
fn test_country_from_str() {
    assert_eq!(Country::from_str("usa").unwrap(), Country::USA);
    assert_eq!(Country::from_str("uk").unwrap(), Country::UK);
    assert_eq!(Country::from_str("canada").unwrap(), Country::Canada);
    assert_eq!(Country::from_str("india").unwrap(), Country::India);
}

#[test]
fn test_location_display() {
    let loc = Location {
        city: Some("San Francisco".to_string()),
        state: Some("CA".to_string()),
        country: Some(Country::USA),
    };
    assert_eq!(loc.display_location(), "San Francisco, CA, USA");
}

#[test]
fn test_location_display_partial() {
    let loc = Location {
        city: Some("London".to_string()),
        state: None,
        country: Some(Country::UK),
    };
    assert_eq!(loc.display_location(), "London, UK");
}

#[test]
fn test_location_display_empty() {
    let loc = Location {
        city: None,
        state: None,
        country: None,
    };
    assert_eq!(loc.display_location(), "");
}

#[test]
fn test_compensation_default_currency() {
    let comp = Compensation::default();
    assert_eq!(comp.currency_or_default(), "USD");

    let comp_with_currency = Compensation {
        currency: Some("EUR".to_string()),
        ..Default::default()
    };
    assert_eq!(comp_with_currency.currency_or_default(), "EUR");
}

#[test]
fn test_jobpost_default() {
    let job = JobPost::default();
    assert_eq!(job.site, Site::Indeed);
    assert!(!job.is_remote);
    assert!(job.title.is_none());
    assert!(job.emails.is_empty());
    assert!(job.job_type.is_empty());
}

#[test]
fn test_jobpost_serialization() {
    let job = JobPost {
        title: Some("Software Engineer".to_string()),
        site: Site::LinkedIn,
        is_remote: true,
        ..Default::default()
    };

    let json = serde_json::to_string(&job).unwrap();
    assert!(json.contains("Software Engineer"));
    assert!(json.contains("\"is_remote\":true"));

    let deserialized: JobPost = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.title.unwrap(), "Software Engineer");
    assert_eq!(deserialized.site, Site::LinkedIn);
    assert!(deserialized.is_remote);
}
