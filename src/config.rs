use crate::{Error, Format, ImageOptions, template};
use laravel::{config::Env, rate_limit};
use std::time::Duration;
use url::Url;

/// Typed package section. Use a persistent shared cache and queue in multi-process apps.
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
    /// Whether the provider registers image routes. Middleware remains opt-in.
    pub register_routes: bool,
    /// Query parameter that selects template preview mode.
    pub preview_parameter: String,
    /// Resolved defaults for templates without overrides.
    pub image: ImageOptions,
    /// Optional fallback image redirect while capture is pending.
    pub fallback_url: Option<Url>,
    /// Successful image response lifetime; zero sends `no-store`.
    pub max_age: Duration,
    /// Metadata and queued uniqueness lifetime.
    pub metadata_ttl: Duration,
    /// Generation lock lifetime; must exceed the capture/job timeout.
    pub lock_timeout: Duration,
    /// Native queue connection override; `None` uses the application's default.
    pub queue_connection: Option<String>,
    /// Native queue name override; `None` uses the job's `og-images` default.
    pub queue: Option<String>,
    /// Shared rate-limit key and limit, also usable by other screenshot producers.
    pub rate_limit: Option<(String, rate_limit::Limit)>,
}

impl Config {
    /// Configure the application URL with 1200 × 630 JPEGs at 2× scale.
    ///
    /// # Errors
    /// Returns an error if `base_url` is not an absolute HTTP(S) URL without credentials.
    pub fn new(base_url: &str) -> Result<Self, Error> {
        Ok(Self {
            base_url: template::http_url(base_url)?,
            disk: "public".into(),
            path: "og-images".into(),
            route_prefix: "/og-image".into(),
            register_routes: true,
            preview_parameter: "ogimage".into(),
            image: ImageOptions::default(),
            fallback_url: None,
            max_age: Duration::from_hours(24),
            metadata_ttl: Duration::from_hours(24),
            lock_timeout: Duration::from_secs(180),
            queue_connection: None,
            queue: None,
            rate_limit: None,
        })
    }

    pub(crate) fn apply_env(&mut self, env: &Env) {
        if let Some(disk) = env.get("OG_IMAGE_DISK") {
            self.disk = disk;
        }
        if let Some(path) = env.get("OG_IMAGE_PATH") {
            self.path = path;
        }
        if let Some(prefix) = env.get("OG_IMAGE_ROUTE_PREFIX") {
            self.route_prefix = prefix;
        }
        self.register_routes = env.get("OG_IMAGE_ROUTES").unwrap_or(self.register_routes);
        if let Some(parameter) = env.get("OG_IMAGE_PREVIEW_PARAMETER") {
            self.preview_parameter = parameter;
        }
        self.image.width = env.get("OG_IMAGE_WIDTH").unwrap_or(self.image.width);
        self.image.height = env.get("OG_IMAGE_HEIGHT").unwrap_or(self.image.height);
        self.image.scale = env.get("OG_IMAGE_SCALE").unwrap_or(self.image.scale);
        self.image.format = env
            .get::<Format>("OG_IMAGE_FORMAT")
            .unwrap_or(self.image.format);
        self.image.quality = env.get("OG_IMAGE_QUALITY").or(self.image.quality);
        self.max_age = Duration::from_secs(
            env.get("OG_IMAGE_MAX_AGE")
                .unwrap_or(self.max_age.as_secs()),
        );
        self.metadata_ttl = Duration::from_secs(
            env.get("OG_IMAGE_METADATA_TTL")
                .unwrap_or(self.metadata_ttl.as_secs()),
        );
        self.lock_timeout = Duration::from_secs(
            env.get("OG_IMAGE_LOCK_TIMEOUT")
                .unwrap_or(self.lock_timeout.as_secs()),
        );
        self.queue_connection = env
            .get("OG_IMAGE_QUEUE_CONNECTION")
            .or(self.queue_connection.take());
        self.queue = env.get("OG_IMAGE_QUEUE").or(self.queue.take());
    }
}
