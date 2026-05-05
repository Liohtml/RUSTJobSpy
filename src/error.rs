use thiserror::Error;

use crate::model::Site;

#[derive(Debug, Error)]
pub enum JobSpyError {
    #[error("LinkedIn error: {0}")]
    LinkedIn(String),

    #[error("Indeed error: {0}")]
    Indeed(String),

    #[error("ZipRecruiter error: {0}")]
    ZipRecruiter(String),

    #[error("Glassdoor error: {0}")]
    Glassdoor(String),

    #[error("Google Jobs error: {0}")]
    GoogleJobs(String),

    #[error("Bayt error: {0}")]
    Bayt(String),

    #[error("Naukri error: {0}")]
    Naukri(String),

    #[error("BDJobs error: {0}")]
    BDJobs(String),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

impl JobSpyError {
    pub fn for_site(site: &Site, msg: impl Into<String>) -> Self {
        let msg = msg.into();
        match site {
            Site::LinkedIn => JobSpyError::LinkedIn(msg),
            Site::Indeed => JobSpyError::Indeed(msg),
            Site::ZipRecruiter => JobSpyError::ZipRecruiter(msg),
            Site::Glassdoor => JobSpyError::Glassdoor(msg),
            Site::Google => JobSpyError::GoogleJobs(msg),
            Site::Bayt => JobSpyError::Bayt(msg),
            Site::Naukri => JobSpyError::Naukri(msg),
            Site::BDJobs => JobSpyError::BDJobs(msg),
        }
    }
}

pub type Result<T> = std::result::Result<T, JobSpyError>;
