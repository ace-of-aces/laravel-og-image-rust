use crate::OgImage;
use futures_util::TryStreamExt;
use laravel::{
    console::{Console, clap},
    container::Inject,
    storage,
};

/// Delete generated images in the configured directory, leaving nested directories alone.
#[derive(Debug, clap::Parser)]
#[command(name = "og-image:clear")]
pub struct ClearOgImages;

#[laravel::console::command]
impl ClearOgImages {
    async fn handle(self, service: Inject<OgImage>, console: &mut Console) -> laravel::Result<()> {
        let disk = storage::disk(&service.config.disk)?;
        let files = disk
            .files(&service.config.path)
            .try_collect::<Vec<_>>()
            .await?;
        for file in &files {
            disk.delete(file).await?;
        }
        if files.is_empty() {
            console.info("No OG images found.");
        } else {
            console.info(format!("Deleted {} OG image(s).", files.len()));
        }
        Ok(())
    }
}

/// Pre-generate one or more trusted page URLs, continuing after individual failures.
#[derive(Debug, clap::Parser)]
#[command(name = "og-image:generate")]
pub struct GenerateOgImages {
    /// Trusted page URLs to fetch and capture.
    #[arg(required = true, num_args = 1..)]
    pub urls: Vec<String>,
}

#[laravel::console::command]
impl GenerateOgImages {
    async fn handle(self, service: Inject<OgImage>, console: &mut Console) -> laravel::Result<u8> {
        let mut succeeded = 0;
        for url in &self.urls {
            match service.generate_for_url(url).await {
                Ok(image) => {
                    succeeded += 1;
                    console.info(format!("Generated: {url} -> {}", image.url));
                }
                Err(error) => console.error(format!("Failed: {url} - {error}")),
            }
        }
        console.info(format!(
            "Done. {succeeded}/{} OG image(s) generated.",
            self.urls.len()
        ));
        Ok(u8::from(succeeded != self.urls.len()))
    }
}
