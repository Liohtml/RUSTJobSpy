# RUSTJobSpy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Port the Python JobSpy library to Rust — a concurrent job board scraper aggregating listings from Indeed, LinkedIn, Glassdoor, Google Jobs, ZipRecruiter, Bayt, Naukri, and BDJobs into a unified data model with CSV/JSON output.

**Architecture:** Async Rust with `tokio` runtime. Each scraper implements a `Scraper` trait with an async `scrape()` method. The orchestrator spawns all scrapers concurrently via `tokio::join!`. Results are collected into a `Vec<JobPost>` and serialized to CSV or JSON.

**Tech Stack:** `reqwest` (HTTP), `scraper` (HTML parsing), `serde`/`serde_json`/`csv` (serialization), `tokio` (async), `thiserror` (errors), `clap` (CLI), `regex` (pattern matching), `chrono` (dates), `html2md` (HTML→Markdown), `tracing` (logging)

---

## File Structure

```
RUSTJobSpy/
├── Cargo.toml
├── src/
│   ├── main.rs                  # CLI entry point (clap)
│   ├── lib.rs                   # Public API: scrape_jobs()
│   ├── model.rs                 # All data models, enums, structs
│   ├── error.rs                 # Error types per site
│   ├── util.rs                  # Salary extraction, email parsing, converters
│   ├── scraper_trait.rs         # Scraper trait + ScraperInput/JobResponse
│   └── scrapers/
│       ├── mod.rs               # Re-exports all scrapers
│       ├── indeed.rs            # Indeed GraphQL scraper
│       ├── linkedin.rs          # LinkedIn HTML scraper
│       ├── glassdoor.rs         # Glassdoor GraphQL scraper
│       ├── google.rs            # Google Jobs scraper
│       ├── ziprecruiter.rs      # ZipRecruiter API scraper
│       ├── bayt.rs              # Bayt.com scraper
│       ├── naukri.rs            # Naukri.com scraper
│       └── bdjobs.rs            # BDJobs scraper
├── tests/
│   ├── model_tests.rs           # Model serialization, Display, defaults
│   ├── util_tests.rs            # Salary extraction, email parsing, converters
│   ├── scraper_trait_tests.rs   # Mock scraper, input building
│   └── integration_tests.rs     # Full scrape_jobs with mock server
└── docs/
    └── superpowers/
        └── plans/
            └── 2026-05-05-rustjobspy.md
```

---

### Task 1: Project Setup — Cargo.toml & Module Skeleton

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/main.rs`
- Create: `src/lib.rs`
- Create: `src/model.rs`
- Create: `src/error.rs`
- Create: `src/util.rs`
- Create: `src/scraper_trait.rs`
- Create: `src/scrapers/mod.rs`
- Create: `src/scrapers/indeed.rs`
- Create: `src/scrapers/linkedin.rs`
- Create: `src/scrapers/glassdoor.rs`
- Create: `src/scrapers/google.rs`
- Create: `src/scrapers/ziprecruiter.rs`
- Create: `src/scrapers/bayt.rs`
- Create: `src/scrapers/naukri.rs`
- Create: `src/scrapers/bdjobs.rs`

- [ ] **Step 1: Write Cargo.toml with all dependencies**

```toml
[package]
name = "rustjobspy"
version = "0.1.0"
edition = "2021"
description = "A Rust port of JobSpy — concurrent job board scraper"
license = "MIT"

[dependencies]
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.12", features = ["json", "cookies"] }
scraper = "0.22"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
csv = "1"
clap = { version = "4", features = ["derive"] }
thiserror = "2"
regex = "1"
chrono = { version = "0.4", features = ["serde"] }
html2md = "0.2"
tracing = "0.1"
tracing-subscriber = "0.3"
url = "2"
rand = "0.8"
async-trait = "0.1"
strum = { version = "0.26", features = ["derive"] }

[dev-dependencies]
wiremock = "0.6"
tokio-test = "0.4"
```

- [ ] **Step 2: Create empty module files with placeholder module declarations**

`src/lib.rs`:
```rust
pub mod model;
pub mod error;
pub mod util;
pub mod scraper_trait;
pub mod scrapers;
```

`src/model.rs`:
```rust
// Data models for RUSTJobSpy
```

`src/error.rs`:
```rust
// Site-specific error types
```

`src/util.rs`:
```rust
// Utility functions: salary extraction, email parsing, converters
```

`src/scraper_trait.rs`:
```rust
// Scraper trait definition
```

`src/scrapers/mod.rs`:
```rust
pub mod indeed;
pub mod linkedin;
pub mod glassdoor;
pub mod google;
pub mod ziprecruiter;
pub mod bayt;
pub mod naukri;
pub mod bdjobs;
```

Each scraper file (`src/scrapers/indeed.rs`, etc.):
```rust
// <SiteName> scraper implementation
```

`src/main.rs`:
```rust
fn main() {
    println!("RUSTJobSpy");
}
```

- [ ] **Step 3: Verify it compiles**

Run: `cargo check`
Expected: success with no errors

- [ ] **Step 4: Commit**

```bash
git init
git add -A
git commit -m "chore: initialize RUSTJobSpy project with module skeleton"
```

---

### Task 2: Data Models — Enums

**Files:**
- Modify: `src/model.rs`
- Test: `tests/model_tests.rs`

- [ ] **Step 1: Write failing test for Site enum**

`tests/model_tests.rs`:
```rust
use rustjobspy::model::*;

#[test]
fn test_site_display() {
    assert_eq!(Site::Indeed.to_string(), "indeed");
    assert_eq!(Site::LinkedIn.to_string(), "linkedin");
    assert_eq!(Site::ZipRecruiter.to_string(), "zip_recruiter");
    assert_eq!(Site::Glassdoor.to_string(), "glassdoor");
    assert_eq!(Site::Google.to_string(), "google");
    assert_eq!(Site::Bayt.to_string(), "bayt");
    assert_eq!(Site::Naukri.to_string(), "naukri");
    assert_eq!(Site::BDJobs.to_string(), "bdjobs");
}

#[test]
fn test_site_from_str() {
    assert_eq!("indeed".parse::<Site>().unwrap(), Site::Indeed);
    assert_eq!("linkedin".parse::<Site>().unwrap(), Site::LinkedIn);
    assert_eq!("zip_recruiter".parse::<Site>().unwrap(), Site::ZipRecruiter);
}

#[test]
fn test_job_type_display() {
    assert_eq!(JobType::FullTime.to_string(), "fulltime");
    assert_eq!(JobType::PartTime.to_string(), "parttime");
    assert_eq!(JobType::Contract.to_string(), "contract");
    assert_eq!(JobType::Internship.to_string(), "internship");
    assert_eq!(JobType::Temporary.to_string(), "temporary");
}

#[test]
fn test_compensation_interval_display() {
    assert_eq!(CompensationInterval::Yearly.to_string(), "yearly");
    assert_eq!(CompensationInterval::Monthly.to_string(), "monthly");
    assert_eq!(CompensationInterval::Hourly.to_string(), "hourly");
}

#[test]
fn test_description_format_default() {
    assert_eq!(DescriptionFormat::default(), DescriptionFormat::Markdown);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test model_tests`
Expected: FAIL — `Site` not found

- [ ] **Step 3: Implement enums in model.rs**

`src/model.rs`:
```rust
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use strum::{Display, EnumString};

/// Supported job board sites
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum Site {
    #[strum(serialize = "linkedin")]
    LinkedIn,
    #[strum(serialize = "indeed")]
    Indeed,
    #[strum(serialize = "zip_recruiter")]
    ZipRecruiter,
    #[strum(serialize = "glassdoor")]
    Glassdoor,
    #[strum(serialize = "google")]
    Google,
    #[strum(serialize = "bayt")]
    Bayt,
    #[strum(serialize = "naukri")]
    Naukri,
    #[strum(serialize = "bdjobs")]
    BDJobs,
}

/// Employment type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
pub enum JobType {
    #[strum(serialize = "fulltime")]
    FullTime,
    #[strum(serialize = "parttime")]
    PartTime,
    #[strum(serialize = "contract")]
    Contract,
    #[strum(serialize = "temporary")]
    Temporary,
    #[strum(serialize = "internship")]
    Internship,
    #[strum(serialize = "per_diem")]
    PerDiem,
    #[strum(serialize = "nights")]
    Nights,
    #[strum(serialize = "other")]
    Other,
    #[strum(serialize = "summer")]
    Summer,
    #[strum(serialize = "volunteer")]
    Volunteer,
}

/// Salary interval
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
pub enum CompensationInterval {
    Yearly,
    Monthly,
    Weekly,
    Daily,
    Hourly,
}

/// Description output format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
pub enum DescriptionFormat {
    Markdown,
    Html,
    Plain,
}

impl Default for DescriptionFormat {
    fn default() -> Self {
        DescriptionFormat::Markdown
    }
}

/// Where salary data was extracted from
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum SalarySource {
    DirectData,
    Description,
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test model_tests`
Expected: all 5 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/model.rs tests/model_tests.rs
git commit -m "feat: add core enums — Site, JobType, CompensationInterval, DescriptionFormat"
```

---

### Task 3: Data Models — Country Enum

**Files:**
- Modify: `src/model.rs`
- Modify: `tests/model_tests.rs`

- [ ] **Step 1: Write failing test for Country**

Append to `tests/model_tests.rs`:
```rust
#[test]
fn test_country_indeed_domain() {
    assert_eq!(Country::USA.indeed_domain(), "com");
    assert_eq!(Country::UK.indeed_domain(), "co.uk");
    assert_eq!(Country::Canada.indeed_domain(), "ca");
    assert_eq!(Country::Germany.indeed_domain(), "de");
}

#[test]
fn test_country_glassdoor_domain() {
    assert_eq!(Country::USA.glassdoor_domain(), "www.glassdoor.com");
    assert_eq!(Country::UK.glassdoor_domain(), "www.glassdoor.co.uk");
    assert_eq!(Country::Canada.glassdoor_domain(), "www.glassdoor.ca");
}

#[test]
fn test_country_from_str() {
    assert_eq!("usa".parse::<Country>().unwrap(), Country::USA);
    assert_eq!("uk".parse::<Country>().unwrap(), Country::UK);
    assert_eq!("canada".parse::<Country>().unwrap(), Country::Canada);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test model_tests test_country`
Expected: FAIL — `Country` not found

- [ ] **Step 3: Implement Country enum with domain mappings**

Append to `src/model.rs`:
```rust
/// Supported countries with Indeed/Glassdoor domain mappings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumString)]
#[strum(serialize_all = "lowercase")]
pub enum Country {
    Argentina,
    Australia,
    Austria,
    Bahrain,
    Belgium,
    Brazil,
    Canada,
    Chile,
    China,
    Colombia,
    #[strum(serialize = "costarica")]
    CostaRica,
    #[strum(serialize = "czechrepublic")]
    CzechRepublic,
    Denmark,
    Ecuador,
    Egypt,
    Finland,
    France,
    Germany,
    Greece,
    #[strum(serialize = "hongkong")]
    HongKong,
    Hungary,
    India,
    Indonesia,
    Ireland,
    Israel,
    Italy,
    Japan,
    Kuwait,
    Luxembourg,
    Malaysia,
    Mexico,
    Morocco,
    Netherlands,
    #[strum(serialize = "newzealand")]
    NewZealand,
    Nigeria,
    Norway,
    Oman,
    Pakistan,
    Panama,
    Peru,
    Philippines,
    Poland,
    Portugal,
    Qatar,
    Romania,
    #[strum(serialize = "saudiarabia")]
    SaudiArabia,
    Singapore,
    #[strum(serialize = "southafrica")]
    SouthAfrica,
    #[strum(serialize = "southkorea")]
    SouthKorea,
    Spain,
    Sweden,
    Switzerland,
    Taiwan,
    Thailand,
    Turkey,
    Ukraine,
    #[strum(serialize = "uae")]
    UAE,
    #[strum(serialize = "uk")]
    UK,
    #[strum(serialize = "usa")]
    USA,
    Uruguay,
    Venezuela,
    Vietnam,
    Bangladesh,
}

impl Country {
    /// Returns the Indeed domain suffix for this country
    pub fn indeed_domain(&self) -> &'static str {
        match self {
            Country::Argentina => "com.ar",
            Country::Australia => "com.au",
            Country::Austria => "at",
            Country::Bahrain => "com.bh",
            Country::Belgium => "be",
            Country::Brazil => "com.br",
            Country::Canada => "ca",
            Country::Chile => "cl",
            Country::China => "cn",
            Country::Colombia => "com.co",
            Country::CostaRica => "cr",
            Country::CzechRepublic => "cz",
            Country::Denmark => "dk",
            Country::Ecuador => "ec",
            Country::Egypt => "eg",
            Country::Finland => "fi",
            Country::France => "fr",
            Country::Germany => "de",
            Country::Greece => "gr",
            Country::HongKong => "hk",
            Country::Hungary => "hu",
            Country::India => "co.in",
            Country::Indonesia => "id",
            Country::Ireland => "ie",
            Country::Israel => "il",
            Country::Italy => "it",
            Country::Japan => "jp",
            Country::Kuwait => "kw",
            Country::Luxembourg => "lu",
            Country::Malaysia => "com.my",
            Country::Mexico => "com.mx",
            Country::Morocco => "ma",
            Country::Netherlands => "nl",
            Country::NewZealand => "co.nz",
            Country::Nigeria => "ng",
            Country::Norway => "no",
            Country::Oman => "com.om",
            Country::Pakistan => "com.pk",
            Country::Panama => "pa",
            Country::Peru => "pe",
            Country::Philippines => "com.ph",
            Country::Poland => "pl",
            Country::Portugal => "pt",
            Country::Qatar => "qa",
            Country::Romania => "ro",
            Country::SaudiArabia => "sa",
            Country::Singapore => "sg",
            Country::SouthAfrica => "co.za",
            Country::SouthKorea => "kr",
            Country::Spain => "es",
            Country::Sweden => "se",
            Country::Switzerland => "ch",
            Country::Taiwan => "tw",
            Country::Thailand => "co.th",
            Country::Turkey => "com.tr",
            Country::Ukraine => "ua",
            Country::UAE => "ae",
            Country::UK => "co.uk",
            Country::USA => "com",
            Country::Uruguay => "com.uy",
            Country::Venezuela => "co.ve",
            Country::Vietnam => "vn",
            Country::Bangladesh => "com.bd",
        }
    }

    /// Returns the Glassdoor domain for this country
    pub fn glassdoor_domain(&self) -> &'static str {
        match self {
            Country::UK => "www.glassdoor.co.uk",
            Country::Canada => "www.glassdoor.ca",
            Country::Australia => "www.glassdoor.com.au",
            Country::India => "www.glassdoor.co.in",
            Country::Brazil => "www.glassdoor.com.br",
            Country::Mexico => "www.glassdoor.com.mx",
            Country::Argentina => "www.glassdoor.com.ar",
            Country::Singapore => "www.glassdoor.sg",
            Country::HongKong => "www.glassdoor.com.hk",
            Country::NewZealand => "www.glassdoor.co.nz",
            _ => "www.glassdoor.com",
        }
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test model_tests test_country`
Expected: all 3 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/model.rs tests/model_tests.rs
git commit -m "feat: add Country enum with Indeed/Glassdoor domain mappings"
```

---

### Task 4: Data Models — Structs (Location, Compensation, JobPost)

**Files:**
- Modify: `src/model.rs`
- Modify: `tests/model_tests.rs`

- [ ] **Step 1: Write failing tests for structs**

Append to `tests/model_tests.rs`:
```rust
#[test]
fn test_location_display() {
    let loc = Location {
        city: Some("San Francisco".into()),
        state: Some("CA".into()),
        country: Some(Country::USA),
    };
    assert_eq!(loc.display_location(), "San Francisco, CA, USA");
}

#[test]
fn test_location_display_partial() {
    let loc = Location {
        city: Some("London".into()),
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
    let comp = Compensation {
        interval: Some(CompensationInterval::Yearly),
        min_amount: Some(100000.0),
        max_amount: Some(150000.0),
        currency: None,
    };
    assert_eq!(comp.currency_or_default(), "USD");
}

#[test]
fn test_jobpost_default() {
    let job = JobPost::default();
    assert!(job.title.is_none());
    assert!(job.company_name.is_none());
    assert!(job.location.is_none());
    assert!(!job.is_remote);
}

#[test]
fn test_jobpost_serialization() {
    let job = JobPost {
        id: Some("123".into()),
        site: Site::Indeed,
        title: Some("Software Engineer".into()),
        company_name: Some("Acme Corp".into()),
        ..Default::default()
    };
    let json = serde_json::to_string(&job).unwrap();
    assert!(json.contains("Software Engineer"));
    assert!(json.contains("Acme Corp"));
    assert!(json.contains("indeed"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test model_tests test_location`
Expected: FAIL — `Location` not found

- [ ] **Step 3: Implement structs**

Append to `src/model.rs`:
```rust
use chrono::NaiveDate;

/// Geographic location
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Location {
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<Country>,
}

impl Location {
    pub fn display_location(&self) -> String {
        [
            self.city.as_deref(),
            self.state.as_deref(),
            self.country.as_ref().map(|c| c.to_string()).as_deref(),
        ]
        .iter()
        .filter_map(|x| *x)
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// Salary/compensation data
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Compensation {
    pub interval: Option<CompensationInterval>,
    pub min_amount: Option<f64>,
    pub max_amount: Option<f64>,
    pub currency: Option<String>,
}

impl Compensation {
    pub fn currency_or_default(&self) -> &str {
        self.currency.as_deref().unwrap_or("USD")
    }
}

/// A single job posting
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobPost {
    // Identity
    pub id: Option<String>,
    pub site: Site,
    pub job_url: Option<String>,
    pub job_url_direct: Option<String>,

    // Core details
    pub title: Option<String>,
    pub company_name: Option<String>,
    pub company_url: Option<String>,
    pub company_url_direct: Option<String>,
    pub location: Option<Location>,
    pub description: Option<String>,

    // Company metadata
    pub company_industry: Option<String>,
    pub company_addresses: Option<String>,
    pub company_num_employees: Option<String>,
    pub company_revenue: Option<String>,
    pub company_description: Option<String>,
    pub company_logo: Option<String>,
    pub banner_photo_url: Option<String>,

    // Job metadata
    pub job_type: Option<Vec<JobType>>,
    pub compensation: Option<Compensation>,
    pub date_posted: Option<NaiveDate>,
    pub emails: Option<Vec<String>>,
    pub is_remote: bool,
    pub listing_type: Option<String>,
    pub job_level: Option<String>,
    pub job_function: Option<String>,

    // Naukri-specific
    pub skills: Option<Vec<String>>,
    pub experience_range: Option<String>,
    pub company_rating: Option<f64>,
    pub company_reviews_count: Option<i64>,
    pub vacancy_count: Option<i64>,
    pub work_from_home_type: Option<String>,
}
```

Also add a `Default` impl for `Site`:
```rust
impl Default for Site {
    fn default() -> Self {
        Site::Indeed
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test model_tests`
Expected: all tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/model.rs tests/model_tests.rs
git commit -m "feat: add Location, Compensation, JobPost structs"
```

---

### Task 5: Error Types

**Files:**
- Modify: `src/error.rs`

- [ ] **Step 1: Implement site-specific errors**

`src/error.rs`:
```rust
use thiserror::Error;
use crate::model::Site;

#[derive(Error, Debug)]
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

    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON parsing failed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

impl JobSpyError {
    pub fn for_site(site: Site, msg: impl Into<String>) -> Self {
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
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/error.rs
git commit -m "feat: add site-specific error types with thiserror"
```

---

### Task 6: Scraper Trait & Input/Response Types

**Files:**
- Modify: `src/scraper_trait.rs`
- Test: `tests/scraper_trait_tests.rs`

- [ ] **Step 1: Write failing test for ScraperInput and mock scraper**

`tests/scraper_trait_tests.rs`:
```rust
use rustjobspy::scraper_trait::*;
use rustjobspy::model::*;
use rustjobspy::error::Result;

struct MockScraper;

#[async_trait::async_trait]
impl Scraper for MockScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        Ok(JobResponse {
            jobs: vec![JobPost {
                title: Some(format!("Mock Job for {}", input.search_term)),
                site: Site::Indeed,
                ..Default::default()
            }],
        })
    }
}

#[tokio::test]
async fn test_mock_scraper() {
    let scraper = MockScraper;
    let input = ScraperInput {
        site_type: Site::Indeed,
        search_term: "rust developer".into(),
        ..Default::default()
    };
    let result = scraper.scrape(&input).await.unwrap();
    assert_eq!(result.jobs.len(), 1);
    assert_eq!(result.jobs[0].title.as_deref(), Some("Mock Job for rust developer"));
}

#[test]
fn test_scraper_input_defaults() {
    let input = ScraperInput {
        site_type: Site::Indeed,
        search_term: "engineer".into(),
        ..Default::default()
    };
    assert_eq!(input.results_wanted, 15);
    assert_eq!(input.distance, 50);
    assert!(!input.is_remote);
    assert_eq!(input.description_format, DescriptionFormat::Markdown);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test scraper_trait_tests`
Expected: FAIL — `ScraperInput` not found

- [ ] **Step 3: Implement ScraperInput, JobResponse, and Scraper trait**

`src/scraper_trait.rs`:
```rust
use async_trait::async_trait;
use crate::error::Result;
use crate::model::*;

/// Configuration input for a scraper
#[derive(Debug, Clone)]
pub struct ScraperInput {
    pub site_type: Site,
    pub search_term: String,
    pub location: Option<String>,
    pub country: Country,
    pub distance: u32,
    pub is_remote: bool,
    pub job_type: Option<JobType>,
    pub easy_apply: bool,
    pub description_format: DescriptionFormat,
    pub results_wanted: usize,
    pub hours_old: Option<u32>,
    pub request_timeout: u64,

    // LinkedIn-specific
    pub linkedin_fetch_description: bool,
    pub linkedin_company_ids: Option<Vec<String>>,
}

impl Default for ScraperInput {
    fn default() -> Self {
        Self {
            site_type: Site::Indeed,
            search_term: String::new(),
            location: None,
            country: Country::USA,
            distance: 50,
            is_remote: false,
            job_type: None,
            easy_apply: false,
            description_format: DescriptionFormat::Markdown,
            results_wanted: 15,
            hours_old: None,
            request_timeout: 10,
            linkedin_fetch_description: false,
            linkedin_company_ids: None,
        }
    }
}

/// Response from a scraper containing collected job posts
#[derive(Debug, Clone, Default)]
pub struct JobResponse {
    pub jobs: Vec<JobPost>,
}

/// Trait all scrapers must implement
#[async_trait]
pub trait Scraper: Send + Sync {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse>;
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test scraper_trait_tests`
Expected: all 2 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/scraper_trait.rs tests/scraper_trait_tests.rs
git commit -m "feat: add Scraper trait, ScraperInput, and JobResponse"
```

---

### Task 7: Utility Functions — Email Extraction & Salary Parsing

**Files:**
- Modify: `src/util.rs`
- Test: `tests/util_tests.rs`

- [ ] **Step 1: Write failing tests**

`tests/util_tests.rs`:
```rust
use rustjobspy::util::*;
use rustjobspy::model::*;

#[test]
fn test_extract_emails() {
    let text = "Contact us at jobs@example.com or hr@company.org for details";
    let emails = extract_emails(text);
    assert_eq!(emails, vec!["jobs@example.com", "hr@company.org"]);
}

#[test]
fn test_extract_emails_empty() {
    let emails = extract_emails("No emails here");
    assert!(emails.is_empty());
}

#[test]
fn test_extract_salary_hourly() {
    let (min, max, interval) = extract_salary("$25 - $35 per hour").unwrap();
    assert!((min - 25.0).abs() < 0.01);
    assert!((max - 35.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Hourly);
}

#[test]
fn test_extract_salary_yearly() {
    let (min, max, interval) = extract_salary("$100,000 - $150,000 a year").unwrap();
    assert!((min - 100000.0).abs() < 0.01);
    assert!((max - 150000.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Yearly);
}

#[test]
fn test_extract_salary_single() {
    let (min, max, interval) = extract_salary("$80K/yr").unwrap();
    assert!((min - 80000.0).abs() < 0.01);
    assert!((max - 80000.0).abs() < 0.01);
    assert_eq!(interval, CompensationInterval::Yearly);
}

#[test]
fn test_extract_salary_none() {
    assert!(extract_salary("competitive salary").is_none());
}

#[test]
fn test_convert_to_annual() {
    let hourly = Compensation {
        interval: Some(CompensationInterval::Hourly),
        min_amount: Some(50.0),
        max_amount: Some(75.0),
        currency: Some("USD".into()),
    };
    let annual = convert_to_annual(&hourly);
    assert!((annual.min_amount.unwrap() - 104000.0).abs() < 0.01);
    assert!((annual.max_amount.unwrap() - 156000.0).abs() < 0.01);
    assert_eq!(annual.interval, Some(CompensationInterval::Yearly));
}

#[test]
fn test_convert_to_annual_monthly() {
    let monthly = Compensation {
        interval: Some(CompensationInterval::Monthly),
        min_amount: Some(8000.0),
        max_amount: Some(10000.0),
        currency: Some("USD".into()),
    };
    let annual = convert_to_annual(&monthly);
    assert!((annual.min_amount.unwrap() - 96000.0).abs() < 0.01);
    assert!((annual.max_amount.unwrap() - 120000.0).abs() < 0.01);
}

#[test]
fn test_extract_job_type_from_description() {
    let desc = "This is a full-time position with benefits";
    let types = extract_job_type(desc);
    assert!(types.contains(&JobType::FullTime));
}

#[test]
fn test_extract_job_type_multiple() {
    let desc = "Part-time or contract role available";
    let types = extract_job_type(desc);
    assert!(types.contains(&JobType::PartTime));
    assert!(types.contains(&JobType::Contract));
}

#[test]
fn test_currency_parser() {
    assert!((parse_currency("$1,234.56").unwrap() - 1234.56).abs() < 0.01);
    assert!((parse_currency("1234").unwrap() - 1234.0).abs() < 0.01);
    assert!((parse_currency("$80K").unwrap() - 80000.0).abs() < 0.01);
}

#[test]
fn test_html_to_markdown() {
    let html = "<h1>Title</h1><p>Hello <b>world</b></p>";
    let md = html_to_markdown(html);
    assert!(md.contains("Title"));
    assert!(md.contains("world"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test util_tests`
Expected: FAIL — `extract_emails` not found

- [ ] **Step 3: Implement utility functions**

`src/util.rs`:
```rust
use regex::Regex;
use std::sync::LazyLock;
use crate::model::*;

static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").unwrap()
});

static SALARY_RANGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$?([\d,]+\.?\d*)\s*[Kk]?\s*[-–to]+\s*\$?([\d,]+\.?\d*)\s*[Kk]?").unwrap()
});

static SALARY_SINGLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$?([\d,]+\.?\d*)\s*[Kk]").unwrap()
});

static CURRENCY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\$€£]?([\d,]+\.?\d*)\s*[Kk]?").unwrap()
});

/// Extract email addresses from text
pub fn extract_emails(text: &str) -> Vec<String> {
    EMAIL_RE
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect()
}

/// Detect compensation interval from text
fn detect_interval(text: &str) -> CompensationInterval {
    let lower = text.to_lowercase();
    if lower.contains("hour") || lower.contains("/hr") {
        CompensationInterval::Hourly
    } else if lower.contains("daily") || lower.contains("/day") || lower.contains("per day") {
        CompensationInterval::Daily
    } else if lower.contains("week") || lower.contains("/wk") {
        CompensationInterval::Weekly
    } else if lower.contains("month") || lower.contains("/mo") {
        CompensationInterval::Monthly
    } else {
        CompensationInterval::Yearly
    }
}

/// Parse a currency string like "$1,234.56" or "$80K" into a float
pub fn parse_currency(s: &str) -> Option<f64> {
    let cleaned = s.replace(['$', '€', '£', ',', ' '], "");
    if cleaned.to_lowercase().ends_with('k') {
        let num_part = &cleaned[..cleaned.len() - 1];
        num_part.parse::<f64>().ok().map(|v| v * 1000.0)
    } else {
        cleaned.parse::<f64>().ok()
    }
}

/// Parse a number string, handling commas and K suffix
fn parse_salary_num(s: &str) -> Option<f64> {
    let cleaned = s.replace(',', "");
    cleaned.parse::<f64>().ok()
}

/// Extract salary range from a text string
/// Returns (min, max, interval) or None if no salary found
pub fn extract_salary(text: &str) -> Option<(f64, f64, CompensationInterval)> {
    let interval = detect_interval(text);

    // Try range pattern first: "$X - $Y"
    if let Some(caps) = SALARY_RANGE_RE.captures(text) {
        let min_str = &caps[1];
        let max_str = &caps[2];
        let mut min = parse_salary_num(min_str)?;
        let mut max = parse_salary_num(max_str)?;

        // Check if K suffix applies
        let full_match = caps.get(0)?.as_str().to_lowercase();
        if full_match.contains('k') {
            if min < 1000.0 { min *= 1000.0; }
            if max < 1000.0 { max *= 1000.0; }
        }

        if min > 0.0 && max >= min {
            return Some((min, max, interval));
        }
    }

    // Try single salary with K: "$80K"
    if let Some(caps) = SALARY_SINGLE_RE.captures(text) {
        let val_str = &caps[1];
        let val = parse_salary_num(val_str)? * 1000.0;
        if val > 0.0 {
            let interval_from_text = detect_interval(text);
            return Some((val, val, interval_from_text));
        }
    }

    None
}

/// Convert compensation to annual equivalent
pub fn convert_to_annual(comp: &Compensation) -> Compensation {
    let multiplier = match comp.interval {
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

/// Extract job types from a description string
pub fn extract_job_type(description: &str) -> Vec<JobType> {
    let lower = description.to_lowercase();
    let mut types = Vec::new();

    let patterns: &[(JobType, &[&str])] = &[
        (JobType::FullTime, &["full-time", "full time", "fulltime", "tiempo completo", "vollzeit"]),
        (JobType::PartTime, &["part-time", "part time", "parttime", "tiempo parcial", "teilzeit"]),
        (JobType::Contract, &["contract", "contractor", "contrato"]),
        (JobType::Temporary, &["temporary", "temp ", "temporal"]),
        (JobType::Internship, &["internship", "intern ", "stage", "praktikum"]),
        (JobType::PerDiem, &["per diem", "per-diem"]),
        (JobType::Volunteer, &["volunteer"]),
    ];

    for (job_type, keywords) in patterns {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            types.push(*job_type);
        }
    }

    types
}

/// Convert HTML to Markdown
pub fn html_to_markdown(html: &str) -> String {
    html2md::parse_html(html)
}

/// Convert HTML to plain text (strip all tags)
pub fn html_to_plain(html: &str) -> String {
    let md = html2md::parse_html(html);
    // Strip remaining markdown formatting
    md.replace("**", "")
        .replace("__", "")
        .replace("# ", "")
        .replace("## ", "")
        .replace("### ", "")
        .replace("* ", "- ")
}

/// Map a string to a Site enum
pub fn map_str_to_site(name: &str) -> Option<Site> {
    name.to_lowercase().parse::<Site>().ok()
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test util_tests`
Expected: all 12 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/util.rs tests/util_tests.rs
git commit -m "feat: add utility functions — email extraction, salary parsing, converters"
```

---

### Task 8: Indeed Scraper

**Files:**
- Modify: `src/scrapers/indeed.rs`

- [ ] **Step 1: Implement Indeed scraper with GraphQL API**

`src/scrapers/indeed.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const GRAPHQL_URL: &str = "https://apis.indeed.com/graphql";

pub struct IndeedScraper {
    client: Client,
    proxies: Vec<String>,
}

impl IndeedScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .cookie_store(true)
            .build()
            .unwrap_or_default();

        Self { client, proxies }
    }

    fn build_filters(&self, input: &ScraperInput) -> Value {
        let mut filters = Vec::new();

        if let Some(job_type) = &input.job_type {
            let jt_code = match job_type {
                JobType::FullTime => "CF3CP",
                JobType::PartTime => "75GKK",
                JobType::Contract => "NJXCK",
                JobType::Temporary => "MISAB",
                JobType::Internship => "VDTG7",
                _ => "",
            };
            if !jt_code.is_empty() {
                filters.push(json!({"filterType": "jt", "values": [jt_code]}));
            }
        }

        if input.is_remote {
            filters.push(json!({"filterType": "remotejob", "values": ["true"]}));
        }

        if input.easy_apply {
            filters.push(json!({"filterType": "iarapply", "values": ["true"]}));
        }

        if let Some(hours) = input.hours_old {
            let seconds = hours * 3600;
            filters.push(json!({"filterType": "dateposted", "values": [seconds.to_string()]}));
        }

        json!(filters)
    }

    async fn scrape_page(
        &self,
        input: &ScraperInput,
        cursor: Option<&str>,
    ) -> Result<(Vec<Value>, Option<String>)> {
        let domain = input.country.indeed_domain();
        let location = input.location.as_deref().unwrap_or("");

        let query = json!({
            "query": "query GetJobs($input: JobSearchInput!) { jobSearch(input: $input) { results { cursor node { id title company { name companyUrl } datePublished description compensation { baseSalary { unitText value { min max } currency } } location { city state country } jobTypes sourceUrl externalApplyUrl } } pageInfo { nextCursor } } }",
            "variables": {
                "input": {
                    "query": input.search_term,
                    "location": location,
                    "limit": 10,
                    "cursor": cursor,
                    "filters": self.build_filters(input),
                    "domain": domain,
                    "radius": input.distance,
                }
            }
        });

        let resp = self
            .client
            .post(GRAPHQL_URL)
            .header("Content-Type", "application/json")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .json(&query)
            .send()
            .await
            .map_err(|e| JobSpyError::Indeed(format!("request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::Indeed(format!(
                "HTTP {} from Indeed API",
                resp.status()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| JobSpyError::Indeed(format!("JSON parse failed: {e}")))?;

        let results = body["data"]["jobSearch"]["results"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        let next_cursor = body["data"]["jobSearch"]["pageInfo"]["nextCursor"]
            .as_str()
            .map(String::from);

        Ok((results, next_cursor))
    }

    fn process_job(&self, node: &Value, input: &ScraperInput) -> Option<JobPost> {
        let job = &node["node"];
        let id = job["id"].as_str()?;
        let title = job["title"].as_str().map(String::from);
        let company_name = job["company"]["name"].as_str().map(String::from);
        let company_url = job["company"]["companyUrl"].as_str().map(String::from);

        let description_html = job["description"].as_str().unwrap_or("");
        let description = match input.description_format {
            DescriptionFormat::Markdown => Some(util::html_to_markdown(description_html)),
            DescriptionFormat::Html => Some(description_html.to_string()),
            DescriptionFormat::Plain => Some(util::html_to_plain(description_html)),
        };

        let emails = description
            .as_deref()
            .map(util::extract_emails)
            .filter(|e| !e.is_empty());

        let location = {
            let loc = &job["location"];
            Some(Location {
                city: loc["city"].as_str().map(String::from),
                state: loc["state"].as_str().map(String::from),
                country: Some(input.country),
            })
        };

        // Parse compensation
        let compensation = {
            let base = &job["compensation"]["baseSalary"];
            let min = base["value"]["min"].as_f64();
            let max = base["value"]["max"].as_f64();
            let unit = base["unitText"].as_str().unwrap_or("YEAR");
            let currency = job["compensation"]["baseSalary"]["currency"]
                .as_str()
                .map(String::from);

            if min.is_some() || max.is_some() {
                let interval = match unit.to_uppercase().as_str() {
                    "HOUR" => Some(CompensationInterval::Hourly),
                    "DAY" => Some(CompensationInterval::Daily),
                    "WEEK" => Some(CompensationInterval::Weekly),
                    "MONTH" => Some(CompensationInterval::Monthly),
                    _ => Some(CompensationInterval::Yearly),
                };
                Some(Compensation {
                    interval,
                    min_amount: min,
                    max_amount: max.or(min),
                    currency,
                })
            } else {
                None
            }
        };

        let date_posted = job["datePublished"]
            .as_str()
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

        let job_types = job["jobTypes"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .filter_map(|s| s.to_lowercase().parse::<JobType>().ok())
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty());

        let domain = input.country.indeed_domain();
        let job_url = Some(format!("https://{domain}.indeed.com/viewjob?jk={id}"));
        let job_url_direct = job["externalApplyUrl"].as_str().map(String::from);

        Some(JobPost {
            id: Some(id.to_string()),
            site: Site::Indeed,
            title,
            company_name,
            company_url,
            job_url,
            job_url_direct,
            location,
            description,
            compensation,
            date_posted,
            emails,
            job_type: job_types,
            is_remote: false, // Determined by filter
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for IndeedScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("Indeed: searching '{}' in {:?}", input.search_term, input.location);

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut cursor: Option<String> = None;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let (results, next_cursor) =
                self.scrape_page(input, cursor.as_deref()).await?;

            if results.is_empty() {
                break;
            }

            for result in &results {
                if jobs.len() >= input.results_wanted {
                    break;
                }

                if let Some(job) = self.process_job(result, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            cursor = next_cursor;
            if cursor.is_none() {
                break;
            }
        }

        info!("Indeed: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/indeed.rs
git commit -m "feat: implement Indeed scraper with GraphQL API"
```

---

### Task 9: LinkedIn Scraper

**Files:**
- Modify: `src/scrapers/linkedin.rs`

- [ ] **Step 1: Implement LinkedIn scraper with HTML parsing**

`src/scrapers/linkedin.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const SEARCH_URL: &str = "https://www.linkedin.com/jobs-guest/jobs/api/seeMoreJobPostings/search";
const JOB_DETAIL_URL: &str = "https://www.linkedin.com/jobs-guest/jobs/api/jobPosting";

pub struct LinkedInScraper {
    client: Client,
}

impl LinkedInScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .cookie_store(true)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn build_search_url(&self, input: &ScraperInput, start: u32) -> String {
        let mut params = vec![
            ("keywords".to_string(), input.search_term.clone()),
            ("start".to_string(), start.to_string()),
            ("f_TPR".to_string(), self.get_time_filter(input)),
        ];

        if let Some(ref loc) = input.location {
            params.push(("location".to_string(), loc.clone()));
        }

        if input.distance > 0 {
            params.push(("distance".to_string(), input.distance.to_string()));
        }

        if input.is_remote {
            params.push(("f_WT".to_string(), "2".to_string()));
        }

        if input.easy_apply {
            params.push(("f_AL".to_string(), "true".to_string()));
        }

        if let Some(ref job_type) = input.job_type {
            let code = match job_type {
                JobType::FullTime => "F",
                JobType::PartTime => "P",
                JobType::Contract => "C",
                JobType::Temporary => "T",
                JobType::Internship => "I",
                JobType::Volunteer => "V",
                _ => "",
            };
            if !code.is_empty() {
                params.push(("f_JT".to_string(), code.to_string()));
            }
        }

        let query = params
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        format!("{SEARCH_URL}?{query}")
    }

    fn get_time_filter(&self, input: &ScraperInput) -> String {
        match input.hours_old {
            Some(h) if h <= 24 => "r86400".to_string(),
            Some(h) if h <= 168 => "r604800".to_string(),
            Some(h) if h <= 720 => "r2592000".to_string(),
            _ => String::new(),
        }
    }

    fn parse_job_card(&self, card_html: &str, input: &ScraperInput) -> Option<JobPost> {
        let doc = Html::parse_fragment(card_html);

        let title_sel = Selector::parse("h3.base-search-card__title").ok()?;
        let company_sel = Selector::parse("h4.base-search-card__subtitle a").ok()?;
        let location_sel = Selector::parse("span.job-search-card__location").ok()?;
        let link_sel = Selector::parse("a.base-card__full-link").ok()?;
        let date_sel = Selector::parse("time").ok()?;

        let title = doc
            .select(&title_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let company_name = doc
            .select(&company_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let company_url = doc
            .select(&company_sel)
            .next()
            .and_then(|e| e.value().attr("href"))
            .map(String::from);

        let location_text = doc
            .select(&location_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let location = location_text.map(|loc_str| {
            let parts: Vec<&str> = loc_str.splitn(3, ", ").collect();
            Location {
                city: parts.first().map(|s| s.to_string()),
                state: parts.get(1).map(|s| s.to_string()),
                country: parts.get(2).and_then(|s| s.parse().ok()),
            }
        });

        let job_url = doc
            .select(&link_sel)
            .next()
            .and_then(|e| e.value().attr("href"))
            .map(|href| href.split('?').next().unwrap_or(href).to_string());

        let id = job_url
            .as_ref()
            .and_then(|url| url.rsplit('/').next())
            .map(String::from);

        let date_posted = doc
            .select(&date_sel)
            .next()
            .and_then(|e| e.value().attr("datetime"))
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

        Some(JobPost {
            id,
            site: Site::LinkedIn,
            title,
            company_name,
            company_url,
            job_url,
            location,
            date_posted,
            is_remote: input.is_remote,
            ..Default::default()
        })
    }

    async fn fetch_description(&self, job_url: &str, format: DescriptionFormat) -> Option<String> {
        let id = job_url.rsplit('/').next()?;
        let url = format!("{JOB_DETAIL_URL}/{id}");

        let resp = self.client.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }

        let html = resp.text().await.ok()?;
        let doc = Html::parse_document(&html);
        let desc_sel = Selector::parse("div.description__text").ok()?;

        let desc_html = doc
            .select(&desc_sel)
            .next()
            .map(|e| e.inner_html())?;

        Some(match format {
            DescriptionFormat::Markdown => util::html_to_markdown(&desc_html),
            DescriptionFormat::Html => desc_html,
            DescriptionFormat::Plain => util::html_to_plain(&desc_html),
        })
    }
}

#[async_trait]
impl Scraper for LinkedInScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("LinkedIn: searching '{}' in {:?}", input.search_term, input.location);

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut start: u32 = 0;
        let page_size: u32 = 25;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let url = self.build_search_url(input, start);
            let resp = self
                .client
                .get(&url)
                .send()
                .await
                .map_err(|e| JobSpyError::LinkedIn(format!("request failed: {e}")))?;

            if resp.status().as_u16() == 429 {
                warn!("LinkedIn: rate limited at offset {start}");
                break;
            }

            if !resp.status().is_success() {
                break;
            }

            let html = resp
                .text()
                .await
                .map_err(|e| JobSpyError::LinkedIn(format!("read body failed: {e}")))?;

            let doc = Html::parse_document(&html);
            let card_sel = Selector::parse("li").unwrap();
            let cards: Vec<_> = doc.select(&card_sel).collect();

            if cards.is_empty() {
                break;
            }

            for card in &cards {
                if jobs.len() >= input.results_wanted {
                    break;
                }

                let card_html = card.html();
                if let Some(mut job) = self.parse_job_card(&card_html, input) {
                    if let Some(ref id) = job.id {
                        if !seen_ids.insert(id.clone()) {
                            continue;
                        }
                    }

                    if input.linkedin_fetch_description {
                        if let Some(ref url) = job.job_url {
                            job.description = self
                                .fetch_description(url, input.description_format)
                                .await;
                            job.emails = job
                                .description
                                .as_deref()
                                .map(util::extract_emails)
                                .filter(|e| !e.is_empty());
                        }
                    }

                    jobs.push(job);
                }
            }

            start += page_size;

            // Rate-limit delay
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        info!("LinkedIn: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Add `urlencoding` to Cargo.toml**

Add under `[dependencies]`:
```toml
urlencoding = "2"
```

- [ ] **Step 3: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 4: Commit**

```bash
git add src/scrapers/linkedin.rs Cargo.toml
git commit -m "feat: implement LinkedIn scraper with HTML parsing"
```

---

### Task 10: Glassdoor Scraper

**Files:**
- Modify: `src/scrapers/glassdoor.rs`

- [ ] **Step 1: Implement Glassdoor GraphQL scraper**

`src/scrapers/glassdoor.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

pub struct GlassdoorScraper {
    client: Client,
}

impl GlassdoorScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .cookie_store(true)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    async fn get_csrf_token(&self, domain: &str) -> Result<String> {
        let url = format!("https://{domain}/Job/jobs.htm");
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| JobSpyError::Glassdoor(format!("CSRF fetch failed: {e}")))?;

        // Extract token from cookies
        let cookies = resp
            .cookies()
            .find(|c| c.name() == "gdToken" || c.name() == "GSESSIONID");

        if let Some(cookie) = cookies {
            Ok(cookie.value().to_string())
        } else {
            // Fallback: extract from HTML
            let html = resp.text().await.unwrap_or_default();
            let token = html
                .find("\"token\":\"")
                .and_then(|start| {
                    let rest = &html[start + 9..];
                    rest.find('"').map(|end| rest[..end].to_string())
                })
                .unwrap_or_default();
            Ok(token)
        }
    }

    async fn scrape_page(
        &self,
        input: &ScraperInput,
        page: u32,
        domain: &str,
    ) -> Result<Vec<Value>> {
        let url = format!("https://{domain}/graph");

        let job_type_id = input.job_type.as_ref().map(|jt| match jt {
            JobType::FullTime => 1,
            JobType::PartTime => 2,
            JobType::Contract => 3,
            JobType::Internship => 4,
            JobType::Temporary => 5,
            _ => 0,
        });

        let mut variables = json!({
            "keyword": input.search_term,
            "numPerPage": 30,
            "pageNumber": page,
            "fromAge": input.hours_old.map(|h| h / 24).unwrap_or(0),
        });

        if let Some(ref loc) = input.location {
            variables["locationString"] = json!(loc);
        }
        if let Some(jt_id) = job_type_id {
            if jt_id > 0 {
                variables["jobTypeId"] = json!(jt_id);
            }
        }

        let payload = json!([{
            "operationName": "JobSearchQuery",
            "variables": variables,
            "query": "query JobSearchQuery($keyword: String, $numPerPage: Int, $pageNumber: Int, $locationString: String, $fromAge: Int, $jobTypeId: Int) { jobListings(contextHolder: { searchParams: { keyword: $keyword, numPerPage: $numPerPage, pageNumber: $pageNumber, locationString: $locationString, fromAge: $fromAge, jobTypeId: $jobTypeId } }) { jobListings { jobview { header { jobTitle ageInDays easyApply } job { description listingId jobSource { name } } overview { shortName squareLogoUrl } map { cityName stateAbbreviation country } compensation { payHigh payLow payPeriod currency { name } } } } totalJobs } }"
        }]);

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| JobSpyError::Glassdoor(format!("request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::Glassdoor(format!(
                "HTTP {}",
                resp.status()
            )));
        }

        let body: Value = resp.json().await.unwrap_or(json!([]));
        let listings = body[0]["data"]["jobListings"]["jobListings"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        Ok(listings)
    }

    fn process_job(&self, listing: &Value, input: &ScraperInput) -> Option<JobPost> {
        let jobview = &listing["jobview"];
        let header = &jobview["header"];
        let job = &jobview["job"];
        let overview = &jobview["overview"];
        let map = &jobview["map"];
        let comp = &jobview["compensation"];

        let listing_id = job["listingId"].as_str().map(String::from)?;
        let title = header["jobTitle"].as_str().map(String::from);
        let company_name = overview["shortName"].as_str().map(String::from);
        let company_logo = overview["squareLogoUrl"].as_str().map(String::from);

        let domain = input.country.glassdoor_domain();
        let job_url = Some(format!("https://{domain}/job-listing/j?jl={listing_id}"));

        let description_html = job["description"].as_str().unwrap_or("");
        let description = match input.description_format {
            DescriptionFormat::Markdown => Some(util::html_to_markdown(description_html)),
            DescriptionFormat::Html => Some(description_html.to_string()),
            DescriptionFormat::Plain => Some(util::html_to_plain(description_html)),
        };

        let emails = description
            .as_deref()
            .map(util::extract_emails)
            .filter(|e| !e.is_empty());

        let location = Some(Location {
            city: map["cityName"].as_str().map(String::from),
            state: map["stateAbbreviation"].as_str().map(String::from),
            country: Some(input.country),
        });

        let compensation = {
            let min = comp["payLow"].as_f64();
            let max = comp["payHigh"].as_f64();
            let period = comp["payPeriod"].as_str().unwrap_or("ANNUAL");
            let currency = comp["currency"]["name"].as_str().map(String::from);

            if min.is_some() || max.is_some() {
                let interval = match period.to_uppercase().as_str() {
                    "HOURLY" => Some(CompensationInterval::Hourly),
                    "WEEKLY" => Some(CompensationInterval::Weekly),
                    "MONTHLY" => Some(CompensationInterval::Monthly),
                    _ => Some(CompensationInterval::Yearly),
                };
                Some(Compensation {
                    interval,
                    min_amount: min,
                    max_amount: max.or(min),
                    currency,
                })
            } else {
                None
            }
        };

        let date_posted = header["ageInDays"]
            .as_i64()
            .and_then(|days| {
                chrono::Local::now()
                    .date_naive()
                    .checked_sub_signed(chrono::Duration::days(days))
            });

        Some(JobPost {
            id: Some(listing_id),
            site: Site::Glassdoor,
            title,
            company_name,
            company_logo,
            job_url,
            location,
            description,
            compensation,
            date_posted,
            emails,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for GlassdoorScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let domain = input.country.glassdoor_domain();
        info!("Glassdoor: searching '{}' on {domain}", input.search_term);

        // Initialize session
        let _ = self.get_csrf_token(domain).await;

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let listings = self.scrape_page(input, page, domain).await?;
            if listings.is_empty() {
                break;
            }

            for listing in &listings {
                if jobs.len() >= input.results_wanted {
                    break;
                }

                if let Some(job) = self.process_job(listing, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            page += 1;
        }

        info!("Glassdoor: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/glassdoor.rs
git commit -m "feat: implement Glassdoor scraper with GraphQL API"
```

---

### Task 11: Google Jobs Scraper

**Files:**
- Modify: `src/scrapers/google.rs`

- [ ] **Step 1: Implement Google Jobs scraper**

`src/scrapers/google.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

pub struct GoogleScraper {
    client: Client,
}

impl GoogleScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn build_search_url(&self, input: &ScraperInput, start: u32) -> String {
        let mut query = format!("{} jobs", input.search_term);

        if let Some(ref loc) = input.location {
            query.push_str(&format!(" in {loc}"));
        }

        if input.is_remote {
            query.push_str(" remote");
        }

        let mut params = vec![
            ("q", query),
            ("ibp", "htl;jobs".to_string()),
            ("start", start.to_string()),
        ];

        if let Some(hours) = input.hours_old {
            let filter = match hours {
                0..=24 => "date_posted:today",
                25..=72 => "date_posted:3days",
                73..=168 => "date_posted:week",
                _ => "date_posted:month",
            };
            params.push(("chips", filter.to_string()));
        }

        let query_str = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        format!("https://www.google.com/search?{query_str}")
    }

    fn parse_results(&self, html: &str, input: &ScraperInput) -> Vec<JobPost> {
        let doc = Html::parse_document(html);
        let mut jobs = Vec::new();

        // Google Jobs uses specific data attributes
        let job_sel = Selector::parse("div.iFjolb").unwrap_or_else(|_| {
            Selector::parse("li.iFjolb").unwrap()
        });
        let title_sel = Selector::parse("div.BjJfJf").ok();
        let company_sel = Selector::parse("div.vNEEBe").ok();
        let location_sel = Selector::parse("div.Qk80Jf").ok();

        for element in doc.select(&job_sel) {
            let title = title_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let company_name = company_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location_text = location_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location = location_text.map(|loc_str| {
                let parts: Vec<&str> = loc_str.splitn(3, ", ").collect();
                Location {
                    city: parts.first().map(|s| s.to_string()),
                    state: parts.get(1).map(|s| s.to_string()),
                    country: Some(input.country),
                }
            });

            // Google job IDs from data attributes
            let id = element
                .value()
                .attr("data-ved")
                .or_else(|| element.value().attr("id"))
                .map(String::from);

            if title.is_some() {
                jobs.push(JobPost {
                    id,
                    site: Site::Google,
                    title,
                    company_name,
                    location,
                    is_remote: input.is_remote,
                    ..Default::default()
                });
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for GoogleScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("Google: searching '{}' in {:?}", input.search_term, input.location);

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut start: u32 = 0;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let url = self.build_search_url(input, start);
            let resp = self
                .client
                .get(&url)
                .send()
                .await
                .map_err(|e| JobSpyError::GoogleJobs(format!("request failed: {e}")))?;

            if resp.status().as_u16() == 429 {
                warn!("Google: rate limited");
                break;
            }

            if !resp.status().is_success() {
                break;
            }

            let html = resp.text().await.unwrap_or_default();
            let page_jobs = self.parse_results(&html, input);

            if page_jobs.is_empty() {
                break;
            }

            for job in page_jobs {
                if jobs.len() >= input.results_wanted {
                    break;
                }
                if let Some(ref id) = job.id {
                    if seen_ids.insert(id.clone()) {
                        jobs.push(job);
                    }
                } else {
                    jobs.push(job);
                }
            }

            start += 10;
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }

        info!("Google: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/google.rs
git commit -m "feat: implement Google Jobs scraper with HTML parsing"
```

---

### Task 12: ZipRecruiter Scraper

**Files:**
- Modify: `src/scrapers/ziprecruiter.rs`

- [ ] **Step 1: Implement ZipRecruiter scraper**

`src/scrapers/ziprecruiter.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashSet;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const API_URL: &str = "https://api.ziprecruiter.com/jobs-app/jobs";

pub struct ZipRecruiterScraper {
    client: Client,
}

impl ZipRecruiterScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .cookie_store(true)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn build_api_url(&self, input: &ScraperInput, page: u32) -> String {
        let mut params = vec![
            ("search", input.search_term.clone()),
            ("page", page.to_string()),
            ("num_per_page", "20".to_string()),
        ];

        if let Some(ref loc) = input.location {
            params.push(("location", loc.clone()));
        }

        if input.distance > 0 {
            params.push(("radius", input.distance.to_string()));
        }

        if let Some(hours) = input.hours_old {
            let days = hours / 24;
            params.push(("days_ago", days.max(1).to_string()));
        }

        if input.is_remote {
            params.push(("remote", "1".to_string()));
        }

        let query = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        format!("{API_URL}?{query}")
    }

    fn process_job(&self, data: &Value, input: &ScraperInput) -> Option<JobPost> {
        let id = data["id"].as_str().map(String::from)?;
        let title = data["name"].as_str().map(String::from);
        let company_name = data["hiring_company"]["name"].as_str().map(String::from);
        let company_url = data["hiring_company"]["url"].as_str().map(String::from);
        let job_url = data["url"].as_str().map(String::from);

        let description_html = data["snippet"].as_str().unwrap_or("");
        let description = match input.description_format {
            DescriptionFormat::Markdown => Some(util::html_to_markdown(description_html)),
            DescriptionFormat::Html => Some(description_html.to_string()),
            DescriptionFormat::Plain => Some(util::html_to_plain(description_html)),
        };

        let emails = description
            .as_deref()
            .map(util::extract_emails)
            .filter(|e| !e.is_empty());

        let city = data["city"].as_str().map(String::from);
        let state = data["state"].as_str().map(String::from);
        let location = Some(Location {
            city,
            state,
            country: Some(input.country),
        });

        let compensation = {
            let min = data["salary_min"].as_f64();
            let max = data["salary_max"].as_f64();
            let interval_str = data["salary_interval"].as_str().unwrap_or("yearly");
            let interval = interval_str.to_lowercase().parse().ok();

            if min.is_some() || max.is_some() {
                Some(Compensation {
                    interval,
                    min_amount: min,
                    max_amount: max.or(min),
                    currency: Some("USD".into()),
                })
            } else {
                None
            }
        };

        let date_posted = data["posted_time"]
            .as_str()
            .and_then(|d| {
                chrono::NaiveDate::parse_from_str(d, "%Y-%m-%dT%H:%M:%S")
                    .ok()
                    .or_else(|| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            });

        Some(JobPost {
            id: Some(id),
            site: Site::ZipRecruiter,
            title,
            company_name,
            company_url,
            job_url,
            location,
            description,
            compensation,
            date_posted,
            emails,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for ZipRecruiterScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("ZipRecruiter: searching '{}' in {:?}", input.search_term, input.location);

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let url = self.build_api_url(input, page);
            let resp = self
                .client
                .get(&url)
                .send()
                .await
                .map_err(|e| JobSpyError::ZipRecruiter(format!("request failed: {e}")))?;

            if !resp.status().is_success() {
                if resp.status().as_u16() == 429 {
                    warn!("ZipRecruiter: rate limited");
                }
                break;
            }

            let body: Value = resp.json().await.unwrap_or(serde_json::json!({}));
            let results = body["jobs"].as_array().cloned().unwrap_or_default();

            if results.is_empty() {
                break;
            }

            for data in &results {
                if jobs.len() >= input.results_wanted {
                    break;
                }
                if let Some(job) = self.process_job(data, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            page += 1;
        }

        info!("ZipRecruiter: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/ziprecruiter.rs
git commit -m "feat: implement ZipRecruiter scraper with REST API"
```

---

### Task 13: Bayt Scraper

**Files:**
- Modify: `src/scrapers/bayt.rs`

- [ ] **Step 1: Implement Bayt scraper**

`src/scrapers/bayt.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::info;

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const BASE_URL: &str = "https://www.bayt.com";

pub struct BaytScraper {
    client: Client,
}

impl BaytScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn parse_jobs(&self, html: &str, input: &ScraperInput) -> Vec<JobPost> {
        let doc = Html::parse_document(html);
        let mut jobs = Vec::new();

        let job_sel = Selector::parse("li[data-js-job]").unwrap_or_else(|_| {
            Selector::parse("div.has-hidden-info").unwrap()
        });
        let title_sel = Selector::parse("h2 a, .jb-title a").ok();
        let company_sel = Selector::parse(".t-default, .jb-company").ok();
        let location_sel = Selector::parse(".jb-loc, [data-automation-id='jobLocation']").ok();

        for element in doc.select(&job_sel) {
            let title = title_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let job_url = title_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .and_then(|e| e.value().attr("href"))
                .map(|href| {
                    if href.starts_with("http") {
                        href.to_string()
                    } else {
                        format!("{BASE_URL}{href}")
                    }
                });

            let company_name = company_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location_text = location_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location = location_text.map(|loc_str| {
                let parts: Vec<&str> = loc_str.splitn(3, ", ").collect();
                Location {
                    city: parts.first().map(|s| s.to_string()),
                    state: parts.get(1).map(|s| s.to_string()),
                    country: parts.get(2).and_then(|s| s.parse().ok()),
                }
            });

            let id = job_url
                .as_ref()
                .and_then(|url| url.rsplit('/').next())
                .map(String::from);

            if title.is_some() {
                jobs.push(JobPost {
                    id,
                    site: Site::Bayt,
                    title,
                    company_name,
                    job_url,
                    location,
                    ..Default::default()
                });
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for BaytScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("Bayt: searching '{}'", input.search_term);

        let url = format!(
            "{BASE_URL}/en/international/jobs/{}-jobs/",
            input.search_term.replace(' ', "-").to_lowercase()
        );

        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| JobSpyError::Bayt(format!("request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::Bayt(format!("HTTP {}", resp.status())));
        }

        let html = resp.text().await.unwrap_or_default();
        let mut jobs = self.parse_jobs(&html, input);
        jobs.truncate(input.results_wanted);

        info!("Bayt: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/bayt.rs
git commit -m "feat: implement Bayt scraper with HTML parsing"
```

---

### Task 14: Naukri Scraper

**Files:**
- Modify: `src/scrapers/naukri.rs`

- [ ] **Step 1: Implement Naukri scraper with API**

`src/scrapers/naukri.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashSet;
use tracing::info;

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const API_URL: &str = "https://www.naukri.com/jobapi/v3/search";

pub struct NaukriScraper {
    client: Client,
}

impl NaukriScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .cookie_store(true);

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn build_api_url(&self, input: &ScraperInput, page: u32) -> String {
        let mut params = vec![
            ("noOfResults", "20".to_string()),
            ("urlType", "search_by_keyword".to_string()),
            ("searchType", "adv".to_string()),
            ("keyword", input.search_term.clone()),
            ("pageNo", page.to_string()),
        ];

        if let Some(ref loc) = input.location {
            params.push(("location", loc.clone()));
        }

        if input.is_remote {
            params.push(("wfhType", "2".to_string()));
        }

        if let Some(ref jt) = input.job_type {
            let code = match jt {
                JobType::FullTime => "fulltime",
                JobType::PartTime => "parttime",
                JobType::Contract => "contract",
                JobType::Internship => "internship",
                JobType::Temporary => "temporary",
                _ => "",
            };
            if !code.is_empty() {
                params.push(("jobType", code.to_string()));
            }
        }

        let query = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        format!("{API_URL}?{query}")
    }

    fn process_job(&self, data: &Value, input: &ScraperInput) -> Option<JobPost> {
        let id = data["jobId"].as_str().map(String::from)?;
        let title = data["title"].as_str().map(String::from);
        let company_name = data["companyName"].as_str().map(String::from);
        let job_url = data["jdURL"].as_str().map(|u| format!("https://www.naukri.com{u}"));

        let description = data["jobDescription"].as_str().map(|d| {
            match input.description_format {
                DescriptionFormat::Markdown => util::html_to_markdown(d),
                DescriptionFormat::Html => d.to_string(),
                DescriptionFormat::Plain => util::html_to_plain(d),
            }
        });

        let emails = description
            .as_deref()
            .map(util::extract_emails)
            .filter(|e| !e.is_empty());

        let city = data["placeholders"]
            .as_array()
            .and_then(|arr| {
                arr.iter().find(|p| p["type"].as_str() == Some("location"))
            })
            .and_then(|p| p["label"].as_str())
            .map(String::from);

        let location = Some(Location {
            city,
            state: None,
            country: Some(Country::India),
        });

        let compensation = {
            let salary_str = data["placeholders"]
                .as_array()
                .and_then(|arr| {
                    arr.iter().find(|p| p["type"].as_str() == Some("salary"))
                })
                .and_then(|p| p["label"].as_str());

            salary_str.and_then(|s| {
                let (min, max, interval) = util::extract_salary(s)?;
                Some(Compensation {
                    interval: Some(interval),
                    min_amount: Some(min),
                    max_amount: Some(max),
                    currency: Some("INR".into()),
                })
            })
        };

        let skills = data["tagsAndSkills"]
            .as_str()
            .map(|s| s.split(',').map(|t| t.trim().to_string()).collect::<Vec<_>>())
            .filter(|v| !v.is_empty());

        let experience_range = data["experienceText"].as_str().map(String::from);
        let company_rating = data["ambitionBoxData"]["AggregateRating"].as_f64();
        let company_reviews_count = data["ambitionBoxData"]["ReviewsCount"].as_i64();
        let vacancy_count = data["vacancy"].as_i64();
        let work_from_home_type = data["wfhType"].as_str().map(String::from);

        let date_posted = data["createdDate"]
            .as_str()
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

        Some(JobPost {
            id: Some(id),
            site: Site::Naukri,
            title,
            company_name,
            job_url,
            location,
            description,
            compensation,
            date_posted,
            emails,
            skills,
            experience_range,
            company_rating,
            company_reviews_count,
            vacancy_count,
            work_from_home_type,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for NaukriScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("Naukri: searching '{}'", input.search_term);

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if jobs.len() >= input.results_wanted {
                break;
            }

            let url = self.build_api_url(input, page);
            let resp = self
                .client
                .get(&url)
                .header("appid", "109")
                .header("systemid", "Naukri")
                .send()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("request failed: {e}")))?;

            if !resp.status().is_success() {
                break;
            }

            let body: Value = resp.json().await.unwrap_or(serde_json::json!({}));
            let results = body["jobDetails"]
                .as_array()
                .cloned()
                .unwrap_or_default();

            if results.is_empty() {
                break;
            }

            for data in &results {
                if jobs.len() >= input.results_wanted {
                    break;
                }
                if let Some(job) = self.process_job(data, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            page += 1;
        }

        info!("Naukri: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/naukri.rs
git commit -m "feat: implement Naukri scraper with API"
```

---

### Task 15: BDJobs Scraper

**Files:**
- Modify: `src/scrapers/bdjobs.rs`

- [ ] **Step 1: Implement BDJobs scraper**

`src/scrapers/bdjobs.rs`:
```rust
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::collections::HashSet;
use tracing::info;

use crate::error::{JobSpyError, Result};
use crate::model::*;
use crate::scraper_trait::*;
use crate::util;

const BASE_URL: &str = "https://jobs.bdjobs.com";

pub struct BDJobsScraper {
    client: Client,
}

impl BDJobsScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let mut builder = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Some(proxy_str) = proxies.first() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }

        let client = builder.build().unwrap_or_default();
        Self { client }
    }

    fn parse_jobs(&self, html: &str, input: &ScraperInput) -> Vec<JobPost> {
        let doc = Html::parse_document(html);
        let mut jobs = Vec::new();

        let job_sel = Selector::parse("div.job-list-item, div.norm_job").unwrap_or_else(|_| {
            Selector::parse("div.joblist-row").unwrap()
        });
        let title_sel = Selector::parse("a.job-title-text, .list-title a").ok();
        let company_sel = Selector::parse(".comp-name-text, .comp-name a").ok();
        let location_sel = Selector::parse(".loction-text, .loc-text").ok();
        let skills_sel = Selector::parse(".skills-text, .key-skills span").ok();

        for element in doc.select(&job_sel) {
            let title = title_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let job_url = title_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .and_then(|e| e.value().attr("href"))
                .map(|href| {
                    if href.starts_with("http") {
                        href.to_string()
                    } else {
                        format!("{BASE_URL}{href}")
                    }
                });

            let company_name = company_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location_text = location_sel
                .as_ref()
                .and_then(|sel| element.select(sel).next())
                .map(|e| e.text().collect::<String>().trim().to_string());

            let location = location_text.map(|loc_str| Location {
                city: Some(loc_str),
                state: None,
                country: Some(Country::Bangladesh),
            });

            let skills = skills_sel.as_ref().map(|sel| {
                element
                    .select(sel)
                    .map(|e| e.text().collect::<String>().trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            }).filter(|v| !v.is_empty());

            let id = job_url
                .as_ref()
                .and_then(|url| url.rsplit('/').next())
                .map(String::from);

            if title.is_some() {
                jobs.push(JobPost {
                    id,
                    site: Site::BDJobs,
                    title,
                    company_name,
                    job_url,
                    location,
                    skills,
                    ..Default::default()
                });
            }
        }

        jobs
    }
}

#[async_trait]
impl Scraper for BDJobsScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        info!("BDJobs: searching '{}'", input.search_term);

        let url = format!(
            "{BASE_URL}/jobsearch.asp?txtsearch={}",
            urlencoding::encode(&input.search_term)
        );

        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| JobSpyError::BDJobs(format!("request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(JobSpyError::BDJobs(format!("HTTP {}", resp.status())));
        }

        let html = resp.text().await.unwrap_or_default();
        let mut jobs = self.parse_jobs(&html, input);
        jobs.truncate(input.results_wanted);

        info!("BDJobs: found {} jobs", jobs.len());
        Ok(JobResponse { jobs })
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/bdjobs.rs
git commit -m "feat: implement BDJobs scraper with HTML parsing"
```

---

### Task 16: Scrapers Module — Registry & Re-exports

**Files:**
- Modify: `src/scrapers/mod.rs`

- [ ] **Step 1: Update mod.rs with re-exports and factory function**

`src/scrapers/mod.rs`:
```rust
pub mod indeed;
pub mod linkedin;
pub mod glassdoor;
pub mod google;
pub mod ziprecruiter;
pub mod bayt;
pub mod naukri;
pub mod bdjobs;

use crate::model::Site;
use crate::scraper_trait::Scraper;

pub use indeed::IndeedScraper;
pub use linkedin::LinkedInScraper;
pub use glassdoor::GlassdoorScraper;
pub use google::GoogleScraper;
pub use ziprecruiter::ZipRecruiterScraper;
pub use bayt::BaytScraper;
pub use naukri::NaukriScraper;
pub use bdjobs::BDJobsScraper;

/// Create a scraper instance for the given site
pub fn create_scraper(site: Site, proxies: Vec<String>) -> Box<dyn Scraper> {
    match site {
        Site::Indeed => Box::new(IndeedScraper::new(proxies)),
        Site::LinkedIn => Box::new(LinkedInScraper::new(proxies)),
        Site::Glassdoor => Box::new(GlassdoorScraper::new(proxies)),
        Site::Google => Box::new(GoogleScraper::new(proxies)),
        Site::ZipRecruiter => Box::new(ZipRecruiterScraper::new(proxies)),
        Site::Bayt => Box::new(BaytScraper::new(proxies)),
        Site::Naukri => Box::new(NaukriScraper::new(proxies)),
        Site::BDJobs => Box::new(BDJobsScraper::new(proxies)),
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/scrapers/mod.rs
git commit -m "feat: add scraper registry with factory function"
```

---

### Task 17: Main Orchestrator — `scrape_jobs()` in lib.rs

**Files:**
- Modify: `src/lib.rs`

- [ ] **Step 1: Implement the `scrape_jobs` orchestrator**

`src/lib.rs`:
```rust
pub mod model;
pub mod error;
pub mod util;
pub mod scraper_trait;
pub mod scrapers;

use error::{JobSpyError, Result};
use model::*;
use scraper_trait::*;
use scrapers::create_scraper;
use tracing::info;

/// Configuration for a scrape_jobs call
#[derive(Debug, Clone)]
pub struct ScrapeConfig {
    pub site_names: Vec<Site>,
    pub search_term: String,
    pub location: Option<String>,
    pub country: Country,
    pub distance: u32,
    pub is_remote: bool,
    pub job_type: Option<JobType>,
    pub easy_apply: bool,
    pub description_format: DescriptionFormat,
    pub results_wanted: usize,
    pub hours_old: Option<u32>,
    pub proxies: Vec<String>,
    pub enforce_annual_salary: bool,
    pub linkedin_fetch_description: bool,
    pub verbose: u8,
}

impl Default for ScrapeConfig {
    fn default() -> Self {
        Self {
            site_names: vec![Site::Indeed],
            search_term: String::new(),
            location: None,
            country: Country::USA,
            distance: 50,
            is_remote: false,
            job_type: None,
            easy_apply: false,
            description_format: DescriptionFormat::Markdown,
            results_wanted: 15,
            hours_old: None,
            proxies: Vec::new(),
            enforce_annual_salary: false,
            linkedin_fetch_description: false,
            verbose: 1,
        }
    }
}

/// Main entry point: scrape jobs from multiple sites concurrently
pub async fn scrape_jobs(config: ScrapeConfig) -> Result<Vec<JobPost>> {
    init_logging(config.verbose);

    if config.search_term.is_empty() {
        return Err(JobSpyError::InvalidInput(
            "search_term is required".into(),
        ));
    }

    info!(
        "Scraping {} site(s) for '{}'",
        config.site_names.len(),
        config.search_term
    );

    let mut handles = Vec::new();

    for site in &config.site_names {
        let scraper = create_scraper(*site, config.proxies.clone());
        let input = ScraperInput {
            site_type: *site,
            search_term: config.search_term.clone(),
            location: config.location.clone(),
            country: config.country,
            distance: config.distance,
            is_remote: config.is_remote,
            job_type: config.job_type,
            easy_apply: config.easy_apply,
            description_format: config.description_format,
            results_wanted: config.results_wanted,
            hours_old: config.hours_old,
            request_timeout: 10,
            linkedin_fetch_description: config.linkedin_fetch_description,
            linkedin_company_ids: None,
        };

        handles.push(tokio::spawn(async move {
            scraper.scrape(&input).await
        }));
    }

    let mut all_jobs = Vec::new();

    for handle in handles {
        match handle.await {
            Ok(Ok(response)) => {
                all_jobs.extend(response.jobs);
            }
            Ok(Err(e)) => {
                tracing::warn!("Scraper error: {e}");
            }
            Err(e) => {
                tracing::warn!("Task join error: {e}");
            }
        }
    }

    // Enforce annual salary if requested
    if config.enforce_annual_salary {
        for job in &mut all_jobs {
            if let Some(ref comp) = job.compensation {
                job.compensation = Some(util::convert_to_annual(comp));
            }
        }
    }

    // Sort by date (newest first), then by site
    all_jobs.sort_by(|a, b| {
        b.date_posted
            .cmp(&a.date_posted)
            .then_with(|| a.site.to_string().cmp(&b.site.to_string()))
    });

    info!("Total jobs collected: {}", all_jobs.len());
    Ok(all_jobs)
}

fn init_logging(verbose: u8) {
    use tracing_subscriber::EnvFilter;

    let filter = match verbose {
        0 => "error",
        1 => "warn",
        _ => "info",
    };

    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .try_init();
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: success

- [ ] **Step 3: Commit**

```bash
git add src/lib.rs
git commit -m "feat: implement scrape_jobs orchestrator with concurrent execution"
```

---

### Task 18: CLI Interface — main.rs with clap

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Implement CLI with clap derive**

`src/main.rs`:
```rust
use clap::Parser;
use rustjobspy::model::*;
use rustjobspy::{ScrapeConfig, scrape_jobs};
use std::io::Write;

#[derive(Parser, Debug)]
#[command(
    name = "rustjobspy",
    version,
    about = "A Rust job board scraper — port of Python JobSpy"
)]
struct Cli {
    /// Job search query
    #[arg(short = 's', long)]
    search_term: String,

    /// Sites to scrape (comma-separated: indeed,linkedin,glassdoor,google,zip_recruiter,bayt,naukri,bdjobs)
    #[arg(short = 'S', long, default_value = "indeed")]
    sites: String,

    /// Location filter
    #[arg(short, long)]
    location: Option<String>,

    /// Country code (e.g., usa, uk, canada, germany)
    #[arg(short, long, default_value = "usa")]
    country: String,

    /// Search radius in miles
    #[arg(short, long, default_value_t = 50)]
    distance: u32,

    /// Filter for remote jobs
    #[arg(long, default_value_t = false)]
    remote: bool,

    /// Job type filter (fulltime, parttime, contract, internship, temporary)
    #[arg(short, long)]
    job_type: Option<String>,

    /// Only show easy-apply positions
    #[arg(long, default_value_t = false)]
    easy_apply: bool,

    /// Number of results per site
    #[arg(short, long, default_value_t = 15)]
    results: usize,

    /// Only show jobs posted within this many hours
    #[arg(long)]
    hours_old: Option<u32>,

    /// Proxy list (comma-separated: user:pass@host:port)
    #[arg(long)]
    proxies: Option<String>,

    /// Normalize all salaries to annual
    #[arg(long, default_value_t = false)]
    annual_salary: bool,

    /// Fetch full LinkedIn descriptions (slower)
    #[arg(long, default_value_t = false)]
    linkedin_descriptions: bool,

    /// Description format: markdown, html, plain
    #[arg(long, default_value = "markdown")]
    format: String,

    /// Output format: csv, json
    #[arg(short, long, default_value = "csv")]
    output: String,

    /// Output file path (stdout if not specified)
    #[arg(long)]
    output_file: Option<String>,

    /// Verbosity: 0=error, 1=warning, 2=info
    #[arg(short, long, default_value_t = 1)]
    verbose: u8,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let sites: Vec<Site> = cli
        .sites
        .split(',')
        .filter_map(|s| s.trim().to_lowercase().parse().ok())
        .collect();

    if sites.is_empty() {
        eprintln!("Error: no valid sites specified. Use: indeed,linkedin,glassdoor,google,zip_recruiter,bayt,naukri,bdjobs");
        std::process::exit(1);
    }

    let country: Country = cli
        .country
        .to_lowercase()
        .parse()
        .unwrap_or(Country::USA);

    let job_type: Option<JobType> = cli
        .job_type
        .as_deref()
        .and_then(|jt| jt.to_lowercase().parse().ok());

    let description_format: DescriptionFormat = cli
        .format
        .to_lowercase()
        .parse()
        .unwrap_or(DescriptionFormat::Markdown);

    let proxies: Vec<String> = cli
        .proxies
        .map(|p| p.split(',').map(|s| s.trim().to_string()).collect())
        .unwrap_or_default();

    let config = ScrapeConfig {
        site_names: sites,
        search_term: cli.search_term,
        location: cli.location,
        country,
        distance: cli.distance,
        is_remote: cli.remote,
        job_type,
        easy_apply: cli.easy_apply,
        description_format,
        results_wanted: cli.results,
        hours_old: cli.hours_old,
        proxies,
        enforce_annual_salary: cli.annual_salary,
        linkedin_fetch_description: cli.linkedin_descriptions,
        verbose: cli.verbose,
    };

    match scrape_jobs(config).await {
        Ok(jobs) => {
            if jobs.is_empty() {
                eprintln!("No jobs found.");
                return;
            }

            let output = match cli.output.as_str() {
                "json" => format_json(&jobs),
                _ => format_csv(&jobs),
            };

            if let Some(ref path) = cli.output_file {
                std::fs::write(path, &output).unwrap_or_else(|e| {
                    eprintln!("Error writing to {path}: {e}");
                    std::process::exit(1);
                });
                eprintln!("Wrote {} jobs to {path}", jobs.len());
            } else {
                print!("{output}");
            }
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn format_csv(jobs: &[rustjobspy::model::JobPost]) -> String {
    let mut wtr = csv::Writer::from_writer(Vec::new());

    // Header
    wtr.write_record(&[
        "site", "title", "company_name", "location", "job_url", "job_url_direct",
        "date_posted", "job_type", "salary_min", "salary_max", "salary_interval",
        "salary_currency", "is_remote", "description", "emails", "company_url",
        "company_industry", "job_level", "job_function", "skills",
    ])
    .ok();

    for job in jobs {
        let location_str = job
            .location
            .as_ref()
            .map(|l| l.display_location())
            .unwrap_or_default();

        let job_type_str = job
            .job_type
            .as_ref()
            .map(|types| {
                types
                    .iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();

        let emails_str = job
            .emails
            .as_ref()
            .map(|e| e.join(", "))
            .unwrap_or_default();

        let skills_str = job
            .skills
            .as_ref()
            .map(|s| s.join(", "))
            .unwrap_or_default();

        wtr.write_record(&[
            &job.site.to_string(),
            job.title.as_deref().unwrap_or(""),
            job.company_name.as_deref().unwrap_or(""),
            &location_str,
            job.job_url.as_deref().unwrap_or(""),
            job.job_url_direct.as_deref().unwrap_or(""),
            &job.date_posted.map(|d| d.to_string()).unwrap_or_default(),
            &job_type_str,
            &job.compensation.as_ref().and_then(|c| c.min_amount).map(|v| v.to_string()).unwrap_or_default(),
            &job.compensation.as_ref().and_then(|c| c.max_amount).map(|v| v.to_string()).unwrap_or_default(),
            &job.compensation.as_ref().and_then(|c| c.interval).map(|i| i.to_string()).unwrap_or_default(),
            job.compensation.as_ref().map(|c| c.currency_or_default()).unwrap_or(""),
            &job.is_remote.to_string(),
            job.description.as_deref().unwrap_or(""),
            &emails_str,
            job.company_url.as_deref().unwrap_or(""),
            job.company_industry.as_deref().unwrap_or(""),
            job.job_level.as_deref().unwrap_or(""),
            job.job_function.as_deref().unwrap_or(""),
            &skills_str,
        ])
        .ok();
    }

    String::from_utf8(wtr.into_inner().unwrap_or_default()).unwrap_or_default()
}

fn format_json(jobs: &[rustjobspy::model::JobPost]) -> String {
    serde_json::to_string_pretty(jobs).unwrap_or_else(|_| "[]".to_string())
}
```

- [ ] **Step 2: Verify it compiles and runs help**

Run: `cargo build`
Then: `cargo run -- --help`
Expected: shows help text with all CLI flags

- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat: implement CLI with clap — CSV/JSON output, all scraper options"
```

---

### Task 19: Integration Smoke Test

**Files:**
- Create: `tests/integration_tests.rs`

- [ ] **Step 1: Write integration test using the public API**

`tests/integration_tests.rs`:
```rust
use rustjobspy::model::*;
use rustjobspy::{ScrapeConfig, scrape_jobs};

#[tokio::test]
async fn test_scrape_jobs_invalid_input() {
    let config = ScrapeConfig {
        search_term: String::new(),
        ..Default::default()
    };
    let result = scrape_jobs(config).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_scrape_config_defaults() {
    let config = ScrapeConfig::default();
    assert_eq!(config.site_names, vec![Site::Indeed]);
    assert_eq!(config.results_wanted, 15);
    assert_eq!(config.distance, 50);
    assert!(!config.is_remote);
    assert!(!config.enforce_annual_salary);
    assert_eq!(config.country, Country::USA);
}

#[test]
fn test_csv_output_format() {
    let jobs = vec![
        JobPost {
            id: Some("1".into()),
            site: Site::Indeed,
            title: Some("Rust Developer".into()),
            company_name: Some("TestCo".into()),
            location: Some(Location {
                city: Some("Austin".into()),
                state: Some("TX".into()),
                country: Some(Country::USA),
            }),
            compensation: Some(Compensation {
                interval: Some(CompensationInterval::Yearly),
                min_amount: Some(120000.0),
                max_amount: Some(180000.0),
                currency: Some("USD".into()),
            }),
            ..Default::default()
        },
    ];

    let json = serde_json::to_string(&jobs).unwrap();
    assert!(json.contains("Rust Developer"));
    assert!(json.contains("TestCo"));
    assert!(json.contains("120000"));
}
```

- [ ] **Step 2: Run integration tests**

Run: `cargo test --test integration_tests`
Expected: all 3 tests PASS

- [ ] **Step 3: Commit**

```bash
git add tests/integration_tests.rs
git commit -m "test: add integration smoke tests for scrape_jobs API"
```

---

### Task 20: Final Build Validation & README

**Files:**
- Modify: `Cargo.toml` (if any version adjustments needed)

- [ ] **Step 1: Run full test suite**

Run: `cargo test`
Expected: all tests pass

- [ ] **Step 2: Run clippy for lint warnings**

Run: `cargo clippy -- -W clippy::all`
Fix any warnings found.

- [ ] **Step 3: Run a real scrape to validate**

Run: `cargo run -- --search-term "software engineer" --sites indeed --results 3 --output json --verbose 2`
Expected: prints JSON with job listings (or graceful error if no network)

- [ ] **Step 4: Commit any final fixes**

```bash
git add -A
git commit -m "chore: final build validation, clippy fixes"
```
