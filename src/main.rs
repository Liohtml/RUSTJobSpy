use clap::Parser;
use rustjobspy::model::{Country, DescriptionFormat, JobPost, JobType, Site};
use rustjobspy::util::map_str_to_site;
use rustjobspy::{ScrapeConfig, scrape_jobs};
use std::io::Write;

/// RUSTJobSpy — concurrent job board scraper (Rust port of JobSpy)
#[derive(Parser, Debug)]
#[command(name = "rustjobspy", version, about)]
struct Cli {
    /// Search query
    #[arg(short = 's', long = "search-term")]
    search_term: String,

    /// Comma-separated site names (e.g. indeed,linkedin,glassdoor)
    #[arg(short = 'S', long = "sites", default_value = "indeed")]
    sites: String,

    /// Location filter
    #[arg(short = 'l', long = "location")]
    location: Option<String>,

    /// Country code (e.g. usa, uk, canada)
    #[arg(short = 'c', long = "country", default_value = "usa")]
    country: String,

    /// Search radius in miles/km
    #[arg(short = 'd', long = "distance", default_value_t = 50)]
    distance: u32,

    /// Filter remote jobs only
    #[arg(long = "remote")]
    remote: bool,

    /// Job type filter (e.g. fulltime, parttime, contract, internship)
    #[arg(short = 'j', long = "job-type")]
    job_type: Option<String>,

    /// Easy apply only
    #[arg(long = "easy-apply")]
    easy_apply: bool,

    /// Results per site
    #[arg(short = 'r', long = "results", default_value_t = 15)]
    results: u32,

    /// Only return jobs posted within this many hours
    #[arg(long = "hours-old")]
    hours_old: Option<u32>,

    /// Comma-separated proxy URLs
    #[arg(long = "proxies")]
    proxies: Option<String>,

    /// Normalize all salaries to annual
    #[arg(long = "annual-salary")]
    annual_salary: bool,

    /// Fetch full LinkedIn job descriptions
    #[arg(long = "linkedin-descriptions")]
    linkedin_descriptions: bool,

    /// Description format: markdown, html, plain
    #[arg(long = "format", default_value = "markdown")]
    format: String,

    /// Output format: csv or json
    #[arg(short = 'o', long = "output", default_value = "csv")]
    output: String,

    /// Output file path (stdout if not set)
    #[arg(long = "output-file")]
    output_file: Option<String>,

    /// Verbosity level (0=warn, 1=info, 2=debug, 3+=trace)
    #[arg(short = 'v', long = "verbose", default_value_t = 1)]
    verbose: u8,
}

fn format_csv(jobs: &[JobPost]) -> String {
    let mut wtr = csv::Writer::from_writer(Vec::new());

    // Write header
    wtr.write_record([
        "site",
        "title",
        "company_name",
        "location",
        "job_url",
        "job_url_direct",
        "date_posted",
        "job_type",
        "salary_min",
        "salary_max",
        "salary_interval",
        "salary_currency",
        "is_remote",
        "description",
        "emails",
        "company_url",
        "company_industry",
        "job_level",
        "job_function",
        "skills",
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
            .iter()
            .map(|jt| format!("{}", jt))
            .collect::<Vec<_>>()
            .join(", ");

        let (sal_min, sal_max, sal_interval, sal_currency) = match &job.compensation {
            Some(c) => (
                c.min_amount
                    .map(|v| format!("{:.0}", v))
                    .unwrap_or_default(),
                c.max_amount
                    .map(|v| format!("{:.0}", v))
                    .unwrap_or_default(),
                c.interval
                    .as_ref()
                    .map(|i| format!("{}", i))
                    .unwrap_or_default(),
                c.currency.clone().unwrap_or_default(),
            ),
            None => (String::new(), String::new(), String::new(), String::new()),
        };

        let emails_str = job.emails.join(", ");
        let skills_str = job
            .skills
            .as_ref()
            .map(|s| s.join(", "))
            .unwrap_or_default();

        wtr.write_record([
            &format!("{}", job.site),
            job.title.as_deref().unwrap_or(""),
            job.company_name.as_deref().unwrap_or(""),
            &location_str,
            job.job_url.as_deref().unwrap_or(""),
            job.job_url_direct.as_deref().unwrap_or(""),
            &job
                .date_posted
                .map(|d| d.to_string())
                .unwrap_or_default(),
            &job_type_str,
            &sal_min,
            &sal_max,
            &sal_interval,
            &sal_currency,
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

fn format_json(jobs: &[JobPost]) -> String {
    serde_json::to_string_pretty(jobs).unwrap_or_else(|_| "[]".to_string())
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // Parse sites
    let sites: Vec<Site> = cli
        .sites
        .split(',')
        .filter_map(|s| {
            let s = s.trim();
            match map_str_to_site(s) {
                Some(site) => Some(site),
                None => {
                    eprintln!("Warning: unknown site '{}', skipping", s);
                    None
                }
            }
        })
        .collect();

    if sites.is_empty() {
        eprintln!("Error: no valid sites specified");
        std::process::exit(1);
    }

    // Parse country
    let country: Country = cli
        .country
        .parse()
        .unwrap_or_else(|_| {
            eprintln!(
                "Warning: unknown country '{}', defaulting to USA",
                cli.country
            );
            Country::USA
        });

    // Parse job type
    let job_type: Option<JobType> = cli.job_type.and_then(|jt| {
        jt.parse().ok().or_else(|| {
            eprintln!("Warning: unknown job type '{}', ignoring", jt);
            None
        })
    });

    // Parse description format
    let description_format: DescriptionFormat = cli
        .format
        .parse()
        .unwrap_or_else(|_| {
            eprintln!(
                "Warning: unknown format '{}', defaulting to markdown",
                cli.format
            );
            DescriptionFormat::Markdown
        });

    // Parse proxies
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
            let output_str = match cli.output.to_lowercase().as_str() {
                "json" => format_json(&jobs),
                _ => format_csv(&jobs),
            };

            match cli.output_file {
                Some(path) => {
                    match std::fs::File::create(&path) {
                        Ok(mut file) => {
                            if let Err(e) = file.write_all(output_str.as_bytes()) {
                                eprintln!("Error writing to file: {}", e);
                                std::process::exit(1);
                            }
                            eprintln!("Output written to {}", path);
                        }
                        Err(e) => {
                            eprintln!("Error creating file '{}': {}", path, e);
                            std::process::exit(1);
                        }
                    }
                }
                None => {
                    print!("{}", output_str);
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}
