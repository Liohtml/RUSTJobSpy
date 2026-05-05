use rustjobspy::model::{
    Compensation, CompensationInterval, Country, DescriptionFormat, JobPost, JobType, Site,
};
use rustjobspy::{ScrapeConfig, scrape_jobs};

#[tokio::test]
async fn test_scrape_jobs_invalid_input() {
    // Empty search_term should return an error
    let config = ScrapeConfig {
        search_term: String::new(),
        ..ScrapeConfig::default()
    };

    let result = scrape_jobs(config).await;
    assert!(result.is_err());

    let err = result.unwrap_err();
    let msg = format!("{}", err);
    assert!(
        msg.contains("search_term"),
        "Error message should mention search_term, got: {}",
        msg
    );
}

#[tokio::test]
async fn test_scrape_jobs_whitespace_only_search_term() {
    let config = ScrapeConfig {
        search_term: "   ".to_string(),
        ..ScrapeConfig::default()
    };

    let result = scrape_jobs(config).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_scrape_config_defaults() {
    let config = ScrapeConfig::default();

    assert_eq!(config.site_names, vec![Site::Indeed]);
    assert_eq!(config.distance, 50);
    assert_eq!(config.results_wanted, 15);
    assert!(!config.is_remote);
    assert!(!config.easy_apply);
    assert!(!config.enforce_annual_salary);
    assert!(!config.linkedin_fetch_description);
    assert_eq!(config.verbose, 1);
    assert!(config.proxies.is_empty());
    assert!(config.location.is_none());
    assert!(config.job_type.is_none());
    assert!(config.hours_old.is_none());
    assert!(config.search_term.is_empty());

    // Check country default is USA
    match config.country {
        Country::USA => {}
        other => panic!("Expected Country::USA, got {:?}", other),
    }

    // Check description format default is Markdown
    match config.description_format {
        DescriptionFormat::Markdown => {}
        other => panic!("Expected DescriptionFormat::Markdown, got {:?}", other),
    }
}

#[test]
fn test_json_output_format() {
    // Verify JobPost serializes to JSON correctly
    let job = JobPost {
        site: Site::Indeed,
        title: Some("Software Engineer".to_string()),
        company_name: Some("Acme Corp".to_string()),
        job_url: Some("https://example.com/job/123".to_string()),
        is_remote: true,
        job_type: vec![JobType::FullTime],
        emails: vec!["hr@acme.com".to_string()],
        compensation: Some(Compensation {
            interval: Some(CompensationInterval::Yearly),
            min_amount: Some(100_000.0),
            max_amount: Some(150_000.0),
            currency: Some("USD".to_string()),
        }),
        ..JobPost::default()
    };

    let json = serde_json::to_string(&job).expect("Should serialize to JSON");

    // Verify key fields are present in the JSON
    assert!(json.contains("Software Engineer"));
    assert!(json.contains("Acme Corp"));
    assert!(json.contains("https://example.com/job/123"));
    assert!(json.contains("hr@acme.com"));
    assert!(json.contains("100000"));
    assert!(json.contains("150000"));

    // Verify it can be deserialized back
    let deserialized: JobPost = serde_json::from_str(&json).expect("Should deserialize from JSON");
    assert_eq!(deserialized.title, Some("Software Engineer".to_string()));
    assert_eq!(deserialized.company_name, Some("Acme Corp".to_string()));
    assert!(deserialized.is_remote);
    assert_eq!(deserialized.job_type, vec![JobType::FullTime]);
    assert_eq!(deserialized.emails, vec!["hr@acme.com".to_string()]);
}

#[test]
fn test_json_output_multiple_jobs() {
    let jobs = vec![
        JobPost {
            site: Site::Indeed,
            title: Some("Job A".to_string()),
            ..JobPost::default()
        },
        JobPost {
            site: Site::LinkedIn,
            title: Some("Job B".to_string()),
            ..JobPost::default()
        },
    ];

    let json = serde_json::to_string_pretty(&jobs).expect("Should serialize vec to JSON");
    let deserialized: Vec<JobPost> =
        serde_json::from_str(&json).expect("Should deserialize vec from JSON");

    assert_eq!(deserialized.len(), 2);
    assert_eq!(deserialized[0].title, Some("Job A".to_string()));
    assert_eq!(deserialized[1].title, Some("Job B".to_string()));
}
