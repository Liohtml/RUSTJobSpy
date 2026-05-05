use headless_chrome::{Browser, LaunchOptions};
use std::time::Duration;
use tracing::{info, warn};

use crate::error::{JobSpyError, Result};

/// Shared headless browser utility for rendering JavaScript-heavy pages.
/// Used as a fallback when HTTP scraping fails (403, Cloudflare, SPA).
pub struct BrowserFetcher {
    browser: Browser,
}

impl BrowserFetcher {
    /// Launch a new headless Chrome instance.
    /// Returns an error if Chrome is not installed or cannot be launched.
    pub fn new() -> Result<Self> {
        let options = LaunchOptions::default_builder()
            .headless(true)
            .sandbox(false)
            .window_size(Some((1920, 1080)))
            .idle_browser_timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| JobSpyError::InvalidInput(format!("Chrome launch options: {e}")))?;

        let browser = Browser::new(options)
            .map_err(|e| JobSpyError::InvalidInput(format!("Failed to launch Chrome: {e}")))?;

        info!("BrowserFetcher: headless Chrome launched successfully");
        Ok(Self { browser })
    }

    /// Navigate to URL, optionally wait for a CSS selector, then return rendered HTML.
    ///
    /// - `url`: the page to navigate to
    /// - `wait_selector`: optional CSS selector to wait for before grabbing content
    /// - `wait_secs`: max seconds to wait for the selector (or sleep time if no selector)
    pub fn fetch_rendered_html(
        &self,
        url: &str,
        wait_selector: Option<&str>,
        wait_secs: u64,
    ) -> Result<String> {
        let tab = self
            .browser
            .new_tab()
            .map_err(|e| JobSpyError::InvalidInput(format!("New tab failed: {e}")))?;

        // Set a realistic user agent
        tab.set_user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            None,
            None,
        )
        .ok();

        // Navigate to the URL
        tab.navigate_to(url)
            .map_err(|e| JobSpyError::InvalidInput(format!("Navigate failed: {e}")))?;

        // Wait for network idle or specific selector
        if let Some(selector) = wait_selector {
            tab.wait_for_element_with_custom_timeout(selector, Duration::from_secs(wait_secs))
                .ok(); // Don't fail if selector not found — page may still have content
        } else {
            std::thread::sleep(Duration::from_secs(wait_secs.min(5)));
        }

        // Additional wait for dynamic content to settle (SPA frameworks like Angular need extra time)
        tab.wait_until_navigated().ok();
        std::thread::sleep(Duration::from_secs(3));

        // Get fully rendered HTML
        let html = tab
            .get_content()
            .map_err(|e| JobSpyError::InvalidInput(format!("Get content failed: {e}")))?;

        tab.close(true).ok();

        info!(
            "BrowserFetcher: got {} bytes from {}",
            html.len(),
            url
        );
        Ok(html)
    }
}

/// Try to create a BrowserFetcher, returning None (with a warning) if Chrome is unavailable.
/// This is the recommended way to get a browser instance in scrapers — it gracefully degrades.
pub fn try_browser() -> Option<BrowserFetcher> {
    match BrowserFetcher::new() {
        Ok(b) => Some(b),
        Err(e) => {
            warn!("BrowserFetcher unavailable (Chrome not installed?): {e}");
            None
        }
    }
}
