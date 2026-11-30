#![doc = include_str!("../README.md")]

mod capture;
mod commands;
mod config;
mod error;
mod hooks;
mod jobs;
mod middleware;
mod provider;
mod service;
mod template;

pub use capture::{BrowsershotCapture, Capture, CloudflareCapture};
pub use commands::{ClearOgImages, GenerateOgImages};
pub use config::Config;
pub use error::Error;
pub use jobs::{GenerateOgImageForUrlJob, GenerateOgImageJob};
pub use middleware::RenderOgImage;
pub use provider::service_provider;
pub use service::{GenerationMetadata, Image, OgImage, PreparedPage};
pub use template::{Format, ImageOptions, Template};

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
