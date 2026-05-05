pub mod bayt;
pub mod bdjobs;
pub mod glassdoor;
pub mod google;
pub mod indeed;
pub mod linkedin;
pub mod naukri;
pub mod ziprecruiter;

pub use bayt::BaytScraper;
pub use bdjobs::BDJobsScraper;
pub use glassdoor::GlassdoorScraper;
pub use google::GoogleScraper;
pub use indeed::IndeedScraper;
pub use linkedin::LinkedInScraper;
pub use naukri::NaukriScraper;
pub use ziprecruiter::ZipRecruiterScraper;

use crate::model::Site;
use crate::scraper_trait::Scraper;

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
