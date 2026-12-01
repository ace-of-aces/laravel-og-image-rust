use crate::{Error, GenerationMetadata};
use spatie_browsershot::Browsershot;
use std::{fmt, sync::Arc};

/// Local or remote Chrome capture using the existing Browsershot package.
#[derive(Clone)]
#[must_use]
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
    pub fn configure(
        mut self,
        configure: impl Fn(Browsershot) -> Browsershot + Send + Sync + 'static,
    ) -> Self {
        self.configure = Arc::new(configure);
        self
    }

    pub(super) async fn capture(&self, metadata: &GenerationMetadata) -> Result<Vec<u8>, Error> {
        let html = metadata.html.clone();
        let options = metadata.options;
        let configure = Arc::clone(&self.configure);
        tokio::task::spawn_blocking(move || {
            let mut browser = configure(Browsershot::html(html))
                .window_size(options.width, options.height)
                .device_scale_factor(options.scale)
                .set_screenshot_type(options.format.extension(), options.quality)
                .timeout(90);
            browser.screenshot().map_err(Error::from)
        })
        .await?
    }
}
