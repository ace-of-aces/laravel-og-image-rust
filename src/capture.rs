use crate::{Error, Format, GenerationMetadata, ImageOptions};
use serde_json::json;
use spatie_browsershot::Browsershot;
use std::{fmt, sync::Arc, time::Duration};
use url::Url;

/// Local or remote Chrome capture using the existing Browsershot package.
#[derive(Clone)]
pub struct BrowsershotCapture {
    configure: Arc<dyn Fn(Browsershot) -> Browsershot + Send + Sync>,
}

impl fmt::Debug for BrowsershotCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BrowsershotCapture").finish_non_exhaustive()
    }
}

impl Default for BrowsershotCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowsershotCapture {
    /// Use local Chrome discovery with the browser sandbox enabled.
    pub fn new() -> Self {
        Self {
            configure: Arc::new(|browser| browser),
        }
    }
    /// Configure Chrome executable, remote CDP connection, wait settings, or other Browsershot options.
    /// Encoding and dimensions are applied afterwards to enforce the hashed image settings.
    #[must_use]
    pub fn configure(
        mut self,
        configure: impl Fn(Browsershot) -> Browsershot + Send + Sync + 'static,
    ) -> Self {
        self.configure = Arc::new(configure);
        self
    }
}

/// Cloudflare Browser Run's HTTP screenshot API. Debug output redacts the bearer token.
#[derive(Clone)]
pub struct CloudflareCapture {
    endpoint: Url,
    token: String,
    client: reqwest::Client,
}

impl fmt::Debug for CloudflareCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudflareCapture")
            .field("endpoint", &self.endpoint)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

impl CloudflareCapture {
    /// Use Cloudflare's account-scoped screenshot endpoint.
    pub fn new(account_id: &str, api_token: impl Into<String>) -> Result<Self, Error> {
        if account_id.is_empty()
            || !account_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(Error::Invalid("invalid account ID".into()));
        }
        Self::at_endpoint(
            &format!(
                "https://api.cloudflare.com/client/v4/accounts/{account_id}/browser-rendering/screenshot"
            ),
            api_token,
        )
    }

    /// Use an explicitly trusted endpoint, for a local fixture or an application proxy.
    pub fn at_endpoint(endpoint: &str, api_token: impl Into<String>) -> Result<Self, Error> {
        let token = api_token.into();
        if token.is_empty() || token.contains(['\r', '\n']) {
            return Err(Error::Invalid("missing or invalid API token".into()));
        }
        Ok(Self {
            endpoint: crate::template::http_url(endpoint)?,
            token,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(90))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }

    async fn capture(&self, metadata: &GenerationMetadata) -> Result<Vec<u8>, Error> {
        let o = &metadata.options;
        let mut screenshot = json!({"type": o.format.extension(), "fullPage": false});
        if let Some(quality) = o.quality {
            screenshot["quality"] = quality.into();
        }
        let body = json!({"html": metadata.html, "viewport": {"width": o.width, "height": o.height, "deviceScaleFactor": o.scale}, "screenshotOptions": screenshot, "gotoOptions": {"waitUntil": "networkidle0"}});
        let response = self
            .client
            .post(self.endpoint.clone())
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if status.is_success() {
            return Ok(response.bytes().await?.to_vec());
        }
        let body = response.text().await?;
        let lower = body.to_ascii_lowercase();
        let code_2001 = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("errors").and_then(|e| e.as_array()).map(|errors| {
                    errors
                        .iter()
                        .any(|e| e.get("code").and_then(|c| c.as_u64()) == Some(2001))
                })
            })
            .unwrap_or(false);
        let retry = if lower.contains("time limit exceeded") {
            Some(3600)
        } else if status.as_u16() == 429
            || code_2001
            || lower.contains("rate limit exceeded")
            || status.is_server_error()
        {
            Some(60)
        } else {
            None
        };
        if let Some(seconds) = retry {
            return Err(Error::RetryAfter(Duration::from_secs(
                retry_after.unwrap_or(seconds).max(1),
            )));
        }
        // Provider bodies can echo request HTML and credentials; retain status but not the raw body.
        Err(Error::Provider {
            status: status.as_u16(),
            message: "screenshot request rejected".into(),
        })
    }
}

/// The available capture backends. Neither backend introduces a separate screenshot crate.
#[derive(Debug, Clone)]
pub enum Capture {
    /// Local Chrome or an explicitly configured remote CDP browser.
    Browsershot(BrowsershotCapture),
    /// Cloudflare's HTTP screenshot API.
    Cloudflare(CloudflareCapture),
}

impl From<BrowsershotCapture> for Capture {
    fn from(value: BrowsershotCapture) -> Self {
        Self::Browsershot(value)
    }
}
impl From<CloudflareCapture> for Capture {
    fn from(value: CloudflareCapture) -> Self {
        Self::Cloudflare(value)
    }
}

impl Capture {
    /// Capture a trusted rendering snapshot. Callers outside `OgImage` must apply their shared limiter.
    pub async fn capture(&self, metadata: &GenerationMetadata) -> Result<Vec<u8>, Error> {
        metadata.options.validate()?;
        match self {
            Self::Cloudflare(provider) => provider.capture(metadata).await,
            Self::Browsershot(provider) => {
                let metadata = metadata.clone();
                let configure = provider.configure.clone();
                tokio::task::spawn_blocking(move || {
                    let o = metadata.options;
                    let mut browser = configure(Browsershot::html(metadata.html))
                        .window_size(o.width, o.height)
                        .device_scale_factor(o.scale)
                        .set_screenshot_type(o.format.extension(), o.quality)
                        .timeout(90);
                    browser.screenshot().map_err(Error::from)
                })
                .await?
            }
        }
    }
}

pub(crate) fn validate_image(bytes: &[u8], o: &ImageOptions) -> Result<(), Error> {
    let expected = match o.format {
        Format::Jpeg => image::ImageFormat::Jpeg,
        Format::Png => image::ImageFormat::Png,
        Format::Webp => image::ImageFormat::WebP,
    };
    if image::guess_format(bytes).ok() != Some(expected) {
        return Err(Error::Image("unexpected encoding".into()));
    }
    let reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), expected);
    let dimensions = reader
        .into_dimensions()
        .map_err(|e| Error::Image(e.to_string()))?;
    if dimensions != (o.width * o.scale, o.height * o.scale) {
        return Err(Error::Image(format!(
            "unexpected dimensions {dimensions:?}"
        )));
    }
    image::load_from_memory_with_format(bytes, expected)
        .map_err(|e| Error::Image(e.to_string()))?;
    Ok(())
}
