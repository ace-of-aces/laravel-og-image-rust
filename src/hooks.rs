use crate::{Error, GenerateOgImageJob, ImageOptions, OgImage, Template};
use laravel::axum::response::Response;
use std::{fmt, future::Future, pin::Pin, sync::Arc};
use url::Url;

type Fallback = dyn Fn(&Url) -> Result<Option<Template>, Error> + Send + Sync;
type ResolveUrl = dyn Fn(&Url) -> Result<Url, Error> + Send + Sync;
type Render = dyn Fn(&Url, &str, &str, &ImageOptions) -> Result<String, Error> + Send + Sync;
type ResponseHook = dyn Fn(OgImage, String) -> Pin<Box<dyn Future<Output = Result<Response, Error>> + Send>>
    + Send
    + Sync;
type Dispatch = dyn Fn(GenerateOgImageJob) -> Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>
    + Send
    + Sync;

#[derive(Clone, Default)]
pub(crate) struct Hooks {
    pub fallback: Option<Arc<Fallback>>,
    pub resolve_url: Option<Arc<ResolveUrl>>,
    pub render: Option<Arc<Render>>,
    pub response: Option<Arc<ResponseHook>>,
    pub dispatch: Option<Arc<Dispatch>>,
}

impl fmt::Debug for Hooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hooks").finish_non_exhaustive()
    }
}

impl OgImage {
    /// Resolve the capture page URL independently of the incoming page URL.
    /// The resolved HTTP(S) URL is used for asset resolution and cached preview metadata.
    #[must_use]
    pub fn resolve_url_using(
        mut self,
        callback: impl Fn(&Url) -> Result<Url, Error> + Send + Sync + 'static,
    ) -> Self {
        self.hooks.resolve_url = Some(Arc::new(callback));
        self
    }

    /// Resolve a fallback per page, optionally rendering a native view. `None` skips injection.
    #[must_use]
    pub fn fallback_using(
        mut self,
        callback: impl Fn(&Url) -> Result<Option<Template>, Error> + Send + Sync + 'static,
    ) -> Self {
        self.hooks.fallback = Some(Arc::new(callback));
        self
    }

    /// Replace screenshot HTML rendering. The returned HTML participates in the content hash.
    #[must_use]
    pub fn render_using(
        mut self,
        callback: impl Fn(&Url, &str, &str, &ImageOptions) -> Result<String, Error>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.hooks.render = Some(Arc::new(callback));
        self
    }

    /// Replace the image-serving action. Call `default_response` to decorate its result.
    #[must_use]
    pub fn response_using<F, Fut>(mut self, callback: F) -> Self
    where
        F: Fn(OgImage, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Response, Error>> + Send + 'static,
    {
        self.hooks.response = Some(Arc::new(move |service, filename| {
            Box::pin(callback(service, filename))
        }));
        self
    }

    /// Replace dispatch with an application's native job or dispatch options.
    /// Custom jobs must call the supplied job's `run` and `release_pending` methods,
    /// preserving uniqueness through retries and releasing it on terminal failure.
    #[must_use]
    pub fn dispatch_using<F, Fut>(mut self, callback: F) -> Self
    where
        F: Fn(GenerateOgImageJob) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.hooks.dispatch = Some(Arc::new(move |job| Box::pin(callback(job))));
        self
    }
}
