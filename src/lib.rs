#![doc = include_str!("../README.md")]

mod capture;
mod jobs;
mod template;

pub use capture::{BrowsershotCapture, Capture, CloudflareCapture};
pub use jobs::{GenerateOgImageForUrlJob, GenerateOgImageJob};
pub use template::{Format, ImageOptions, Template};

use laravel::{
    axum::{
        body::Body,
        extract::Path,
        http::{StatusCode, header},
        response::{IntoResponse, Response},
    },
    cache,
    container::Inject,
    queue, rate_limit,
    routing::Router,
    storage,
    time::ToSpan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use url::Url;

/// Failures while preparing, capturing, or storing an image.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Invalid configuration, markup, or image identifier.
    #[error("invalid OG image input: {0}")]
    Invalid(String),
    /// The requested metadata is absent or expired.
    #[error("OG image metadata not found")]
    NotFound,
    /// A capture is temporarily unavailable. Jobs release without consuming an error.
    #[error("capture unavailable; retry in {0:?}")]
    RetryAfter(Duration),
    /// A provider rejected the request without a retry delay.
    #[error("capture provider returned HTTP {status}: {message}")]
    Provider {
        /// HTTP status from the provider.
        status: u16,
        /// Sanitized provider error (never includes credentials).
        message: String,
    },
    /// Browser capture failed.
    #[error(transparent)]
    Browser(#[from] spatie_browsershot::Error),
    /// HTTP transport failed.
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    /// The provider did not return the requested image.
    #[error("capture returned an invalid image: {0}")]
    Image(String),
    /// Cache, storage, queue, or framework failure.
    #[error("{0}")]
    Framework(laravel::Error),
    /// Blocking browser task failed.
    #[error(transparent)]
    Task(#[from] tokio::task::JoinError),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Framework(error)
    }
}

/// Package configuration. Use a persistent shared cache and queue in multi-process apps.
#[derive(Debug, Clone)]
pub struct Config {
    /// Absolute public application URL; image URLs never expose the storage backend.
    pub base_url: Url,
    /// Framework filesystem disk.
    pub disk: String,
    /// Directory on that disk.
    pub path: String,
    /// Public image route prefix, starting with `/`.
    pub route_prefix: String,
    /// Query parameter that selects template preview mode.
    pub preview_parameter: String,
    /// Resolved defaults for templates without overrides.
    pub image: ImageOptions,
    /// Optional fallback image redirect. Defaults to a retryable 503, not a blog-specific URL.
    pub fallback_url: Option<Url>,
    /// Successful image response lifetime; zero sends `no-store`.
    pub max_age: Duration,
    /// Metadata and queued uniqueness lifetime.
    pub metadata_ttl: Duration,
    /// Shared rate-limit key and limit, also usable by other screenshot producers.
    pub rate_limit: Option<(String, rate_limit::Limit)>,
}

impl Config {
    /// Configure the application URL with 1200 × 630 JPEGs at 2× scale.
    pub fn new(base_url: &str) -> Result<Self, Error> {
        Ok(Self {
            base_url: template::http_url(base_url)?,
            disk: "public".into(),
            path: "og-images".into(),
            route_prefix: "/og-image".into(),
            preview_parameter: "ogimage".into(),
            image: ImageOptions::default(),
            fallback_url: None,
            max_age: Duration::from_secs(86400),
            metadata_ttl: Duration::from_secs(86400),
            rate_limit: None,
        })
    }
}

/// Cached immutable rendering snapshot. Keep the cache private: templates may contain drafts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationMetadata {
    /// Original page URL, with the preview parameter removed.
    pub page_url: Url,
    /// URL for browser-based template inspection.
    pub preview_url: Url,
    /// Complete preview HTML, including the page's head and an absolute base URL.
    pub html: String,
    /// Resolved capture options.
    pub options: ImageOptions,
}

/// An image's public identifier and URLs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    /// SHA-256 rendering hash and extension.
    pub filename: String,
    /// Stable URL through the application route.
    pub url: Url,
    /// Storage-relative path.
    pub path: String,
}

/// Prepared page HTML and its optional image.
#[derive(Debug, Clone)]
pub struct PreparedPage {
    /// Normal HTML with social tags, or just the template in preview mode.
    pub html: String,
    /// Absent when neither a template nor a fallback template exists.
    pub image: Option<Image>,
}

/// OG-image service, registered as a framework singleton for routes and queued jobs.
#[derive(Debug, Clone)]
pub struct OgImage {
    config: Config,
    capture: Arc<Capture>,
    client: reqwest::Client,
}

impl OgImage {
    /// Validate configuration and select a capture backend.
    pub fn new(config: Config, capture: impl Into<Capture>) -> Result<Self, Error> {
        config.image.validate()?;
        if config.metadata_ttl.is_zero()
            || config.preview_parameter.is_empty()
            || !config.route_prefix.starts_with('/')
            || config.route_prefix.contains(['?', '#', '{', '}'])
            || config
                .path
                .split('/')
                .any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err(Error::Invalid(
                "invalid lifetime, preview parameter, route prefix, or storage path".into(),
            ));
        }
        Ok(Self {
            config,
            capture: Arc::new(capture.into()),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()?,
        })
    }

    /// Register the image endpoint on a framework router.
    pub fn routes(&self, router: &mut Router) {
        router.get(
            &format!(
                "{}/{{filename}}",
                self.config.route_prefix.trim_end_matches('/')
            ),
            serve,
        );
    }

    /// Prepare trusted application HTML. The fallback template is used only if none is present.
    /// Call this only for successful HTML responses, not JSON, redirects, or streams.
    pub async fn prepare(
        &self,
        page_url: &str,
        html: &str,
        fallback: Option<&Template>,
    ) -> Result<PreparedPage, Error> {
        let mut page_url = template::http_url(page_url)?;
        let preview = page_url
            .query_pairs()
            .any(|(k, _)| k == self.config.preview_parameter);
        let query: Vec<_> = page_url
            .query_pairs()
            .filter(|(k, _)| k != &self.config.preview_parameter)
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        page_url.set_query(None);
        page_url.set_fragment(None);
        if !query.is_empty() {
            page_url.query_pairs_mut().extend_pairs(query);
        }
        let html = template::with_fallback(html, fallback)?;
        let Some((content, options, head)) = template::extract(&html, &self.config.image)? else {
            return Ok(PreparedPage { html, image: None });
        };
        let snapshot = template::preview(&page_url, &head, &content, &options);
        let hash = format!(
            "{:x}",
            Sha256::digest(
                format!(
                    "og-image-v1\0{snapshot}\0{}",
                    serde_json::to_string(&options).map_err(|e| Error::Invalid(e.to_string()))?
                )
                .as_bytes()
            )
        );
        let filename = format!("{hash}.{}", options.format.extension());
        let image = self.image(&filename)?;
        let mut preview_url = page_url.clone();
        preview_url
            .query_pairs_mut()
            .append_pair(&self.config.preview_parameter, "");
        let metadata = GenerationMetadata {
            page_url,
            preview_url,
            html: snapshot.clone(),
            options,
        };
        cache::add(
            &self.metadata_key(&filename),
            &metadata,
            self.config.metadata_ttl,
        )
        .await?;
        let output = if preview {
            snapshot
        } else {
            template::social_tags(&html, image.url.as_str())?
        };
        Ok(PreparedPage {
            html: output,
            image: Some(image),
        })
    }

    /// Look up generation metadata. No capture or page fetch occurs.
    pub async fn metadata(&self, filename: &str) -> Result<Option<GenerationMetadata>, Error> {
        self.image(filename)?;
        Ok(cache::get(&self.metadata_key(filename)).await?)
    }

    /// Fetch a trusted page, discover its template, and generate its image now.
    /// Never pass arbitrary visitor-controlled URLs: page and browser fetches can reach private networks.
    pub async fn generate_for_url(&self, page_url: &str) -> Result<Image, Error> {
        template::http_url(page_url)?;
        let response = self.client.get(page_url).send().await?.error_for_status()?;
        let final_url = response.url().to_string();
        let html = response.text().await?;
        let image = self
            .prepare(&final_url, &html, None)
            .await?
            .image
            .ok_or_else(|| Error::Invalid("page has no OG template".into()))?;
        self.generate(&image.filename).await?;
        Ok(image)
    }

    /// Generate a cached snapshot under a distributed lock. Existing images are never recaptured.
    pub async fn generate(&self, filename: &str) -> Result<(), Error> {
        let image = self.image(filename)?;
        let lock = cache::lock(&format!("og-image:generate:{filename}"), 3.minutes())?;
        lock.get(|| async { Ok(self.generate_locked(&image).await) })
            .await?
            .ok_or(Error::RetryAfter(Duration::from_secs(5)))??;
        Ok(())
    }

    async fn generate_locked(&self, image: &Image) -> Result<(), Error> {
        let disk = storage::disk(&self.config.disk)?;
        if disk.exists(&image.path).await? {
            return Ok(());
        }
        let metadata = self
            .metadata(&image.filename)
            .await?
            .ok_or(Error::NotFound)?;
        if let Some((key, limit)) = &self.config.rate_limit {
            rate_limit::attempt(key, *limit)
                .await?
                .map_err(|e| Error::RetryAfter(e.retry_after().into()))?;
        }
        let bytes = self.capture.capture(&metadata).await?;
        capture::validate_image(&bytes, &metadata.options)?;
        disk.put(&image.path, bytes).await?;
        Ok(())
    }

    /// Queue at most one pending job per filename. Returns whether a job was dispatched.
    pub async fn enqueue(&self, filename: &str) -> Result<bool, Error> {
        self.image(filename)?;
        if self.metadata(filename).await?.is_none() {
            return Err(Error::NotFound);
        }
        let lock = cache::lock(&Self::pending_key(filename), self.config.metadata_ttl)?;
        if !lock.acquire().await? {
            return Ok(false);
        }
        let job = GenerateOgImageJob {
            filename: filename.into(),
            owner: lock.owner().into(),
        };
        if let Err(error) = queue::dispatch(job).await {
            lock.release().await?;
            return Err(error.into());
        }
        Ok(true)
    }

    /// Stream an existing image from any framework disk, or enqueue and return an uncached fallback.
    /// Unknown or malformed names return 404 and never trigger a capture.
    pub async fn response(&self, filename: &str) -> Result<Response, Error> {
        let image = match self.image(filename) {
            Ok(image) => image,
            Err(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
        };
        let disk = storage::disk(&self.config.disk)?;
        match disk.read_stream(&image.path).await {
            Ok(file) => {
                let format = template::filename_format(filename)?;
                let cache_control = if self.config.max_age.is_zero() {
                    "no-store".into()
                } else {
                    format!(
                        "public, max-age={}, immutable",
                        self.config.max_age.as_secs()
                    )
                };
                Ok(Response::builder()
                    .header(header::CONTENT_TYPE, format.mime_type())
                    .header(header::CACHE_CONTROL, cache_control)
                    .header(header::CONTENT_LENGTH, file.metadata.size)
                    .header("x-content-type-options", "nosniff")
                    .body(Body::from_stream(file.stream))
                    .map_err(|e| Error::Invalid(e.to_string()))?)
            }
            Err(error) if error.is::<storage::NotFound>() => {
                if self.metadata(filename).await?.is_none() {
                    return Ok(StatusCode::NOT_FOUND.into_response());
                }
                self.enqueue(filename).await?;
                let mut response = Response::builder()
                    .status(if self.config.fallback_url.is_some() {
                        StatusCode::FOUND
                    } else {
                        StatusCode::SERVICE_UNAVAILABLE
                    })
                    .header(header::CACHE_CONTROL, "no-store")
                    .header(header::RETRY_AFTER, "60");
                if let Some(url) = &self.config.fallback_url {
                    response = response.header(header::LOCATION, url.as_str());
                }
                Ok(response
                    .body(Body::empty())
                    .map_err(|e| Error::Invalid(e.to_string()))?)
            }
            Err(error) => Err(error.into()),
        }
    }

    fn image(&self, filename: &str) -> Result<Image, Error> {
        template::filename_format(filename)?;
        let url = self
            .config
            .base_url
            .join(&format!(
                "{}/{filename}",
                self.config.route_prefix.trim_end_matches('/')
            ))
            .map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(Image {
            filename: filename.into(),
            url,
            path: format!("{}/{filename}", self.config.path),
        })
    }

    fn metadata_key(&self, filename: &str) -> String {
        format!("og-image:metadata:{filename}")
    }
    pub(crate) fn pending_key(filename: &str) -> String {
        format!("og-image:pending:{filename}")
    }
}

async fn serve(
    Path(filename): Path<String>,
    service: Inject<OgImage>,
) -> laravel::Result<Response> {
    service.response(&filename).await.map_err(Into::into)
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
