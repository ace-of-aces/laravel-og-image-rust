use crate::{Error, OgImage};
use laravel::{
    cache,
    container::Inject,
    queue::{Attempt, Queueable, job},
};

/// Unique generation job. Dispatch through [`OgImage::enqueue`] so the pending lock is acquired.
#[derive(Debug, Queueable)]
pub struct GenerateOgImageJob {
    /// Validated content-hashed filename.
    pub filename: String,
    /// Pending lock's owner token, transferred from dispatch to worker.
    pub owner: String,
}

#[job(name = "spatie.og-image.generate", queue = "og-images", retry_for = 1.days(), max_errors = 3, backoff = [60.seconds(), 10.minutes(), 1.hours()], timeout = 2.minutes())]
impl GenerateOgImageJob {
    async fn handle(self, service: Inject<OgImage>, attempt: &Attempt) -> laravel::Result<()> {
        let result = service.generate(&self.filename).await;
        if release_retry(&result, attempt) {
            return Ok(());
        }
        match result {
            Ok(()) | Err(Error::NotFound) => {
                self.release().await?;
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn failed(self) -> laravel::Result<()> {
        self.release().await
    }
}

impl GenerateOgImageJob {
    async fn release(&self) -> laravel::Result<()> {
        cache::restore_lock(&OgImage::pending_key(&self.filename), &self.owner)?
            .release()
            .await?;
        Ok(())
    }
}

/// Discover an image from a trusted URL on the queue, using the same service and shared limiter.
#[derive(Debug, Queueable)]
pub struct GenerateOgImageForUrlJob {
    /// Trusted page URL, never arbitrary visitor input.
    pub url: String,
}

#[job(name = "spatie.og-image.generate-for-url", queue = "og-images", retry_for = 1.days(), max_errors = 3, backoff = [60.seconds(), 10.minutes(), 1.hours()], timeout = 2.minutes())]
impl GenerateOgImageForUrlJob {
    async fn handle(self, service: Inject<OgImage>, attempt: &Attempt) -> laravel::Result<()> {
        let result = service.generate_for_url(&self.url).await.map(|_| ());
        if release_retry(&result, attempt) {
            return Ok(());
        }
        result.map_err(Into::into)
    }
}

fn release_retry(result: &Result<(), Error>, attempt: &Attempt) -> bool {
    let Err(error) = result else {
        return false;
    };
    let retry = match error {
        Error::RetryAfter(delay) => Some(*delay),
        _ => None,
    };
    if let Some(delay) = retry {
        attempt.release(delay);
        true
    } else {
        false
    }
}
