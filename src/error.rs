use std::time::Duration;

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
    /// The provider did not return the requested image.
    #[error("capture returned an invalid image: {0}")]
    Image(String),
    /// Cache, storage, queue, view, or HTTP client failure.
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
