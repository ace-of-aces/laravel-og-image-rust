use crate::Error;
use serde::{Deserialize, Serialize};

/// Supported screenshot encodings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// JPEG (default).
    Jpeg,
    /// PNG, lossless.
    Png,
    /// WebP.
    Webp,
}

impl Format {
    /// Canonical file extension.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    /// HTTP content type.
    #[must_use]
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

impl std::str::FromStr for Format {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "jpeg" | "jpg" => Ok(Self::Jpeg),
            "png" => Ok(Self::Png),
            "webp" => Ok(Self::Webp),
            _ => Err(Error::Invalid("unsupported image format".into())),
        }
    }
}

/// Complete image settings. Dimensions are CSS pixels; output pixels include `scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageOptions {
    /// CSS width, 1–8192.
    pub width: u32,
    /// CSS height, 1–8192.
    pub height: u32,
    /// Integer device scale, 1–3; total output limited to 64 million pixels.
    pub scale: u32,
    /// Output encoding.
    pub format: Format,
    /// JPEG/WebP quality, 1–100; not accepted for PNG.
    pub quality: Option<u8>,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            width: 1200,
            height: 630,
            scale: 2,
            format: Format::Jpeg,
            quality: None,
        }
    }
}

impl ImageOptions {
    /// Validate before capture or hashing.
    ///
    /// # Errors
    /// Returns [`Error::Invalid`] for out-of-range dimensions, scale, pixel count,
    /// or quality, including quality set for PNG.
    pub fn validate(&self) -> Result<(), Error> {
        if !(1..=8192).contains(&self.width)
            || !(1..=8192).contains(&self.height)
            || !(1..=3).contains(&self.scale)
            || u64::from(self.width) * u64::from(self.height) * u64::from(self.scale).pow(2)
                > 64_000_000
            || self
                .quality
                .is_some_and(|quality| !(1..=100).contains(&quality))
            || (self.format == Format::Png && self.quality.is_some())
        {
            return Err(Error::Invalid(
                "invalid dimensions, scale, or quality".into(),
            ));
        }
        Ok(())
    }
}
