use async_trait::async_trait;
use rustjobspy::error::Result;
use rustjobspy::model::{DescriptionFormat, JobPost, Site};
use rustjobspy::scraper_trait::{JobResponse, Scraper, ScraperInput};

struct MockScraper {
    jobs: Vec<JobPost>,
}

#[async_trait]
impl Scraper for MockScraper {
    async fn scrape(&self, _input: &ScraperInput) -> Result<JobResponse> {
        Ok(JobResponse {
            jobs: self.jobs.clone(),
        })
    }
}

#[tokio::test]
async fn test_mock_scraper() {
    let scraper = MockScraper {
        jobs: vec![
            JobPost {
                title: Some("Rust Developer".to_string()),
                site: Site::Indeed,
                ..Default::default()
            },
            JobPost {
                title: Some("Go Developer".to_string()),
                site: Site::LinkedIn,
                ..Default::default()
            },
        ],
    };

    let input = ScraperInput::default();
    let response = scraper.scrape(&input).await.unwrap();
    assert_eq!(response.jobs.len(), 2);
    assert_eq!(response.jobs[0].title.as_deref(), Some("Rust Developer"));
    assert_eq!(response.jobs[1].title.as_deref(), Some("Go Developer"));
}

#[test]
fn test_scraper_input_defaults() {
    let input = ScraperInput::default();
    assert_eq!(input.distance, 50);
    assert_eq!(input.results_wanted, 15);
    assert_eq!(input.request_timeout, 10);
    assert_eq!(input.description_format, DescriptionFormat::Markdown);
    assert!(!input.is_remote);
    assert!(!input.linkedin_fetch_description);
    assert!(input.search_term.is_none());
    assert!(input.location.is_none());
    assert!(input.job_type.is_none());
}
