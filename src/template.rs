use crate::Error;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use url::Url;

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
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
    /// HTTP content type.
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
    fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "jpeg" | "jpg" => Ok(Self::Jpeg),
            "png" => Ok(Self::Png),
            "webp" => Ok(Self::Webp),
            _ => Err(Error::Invalid("unsupported image format".into())),
        }
    }
}

impl std::str::FromStr for Format {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// Complete image settings. Dimensions are CSS pixels; output pixels include `scale`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    pub fn validate(&self) -> Result<(), Error> {
        if !(1..=8192).contains(&self.width)
            || !(1..=8192).contains(&self.height)
            || !(1..=3).contains(&self.scale)
            || u64::from(self.width) * u64::from(self.height) * u64::from(self.scale).pow(2)
                > 64_000_000
            || self.quality.is_some_and(|q| !(1..=100).contains(&q))
            || (self.format == Format::Png && self.quality.is_some())
        {
            return Err(Error::Invalid(
                "invalid dimensions, scale, or quality".into(),
            ));
        }
        Ok(())
    }
}

/// Trusted application HTML inside an inert OG template. Text must already be HTML-escaped.
#[derive(Debug, Clone)]
#[must_use]
pub struct Template {
    html: String,
    options: Option<ImageOptions>,
    url: Option<Url>,
}

impl Template {
    /// Create a template using service defaults.
    pub fn new(html: impl Into<String>) -> Self {
        Self {
            html: html.into(),
            options: None,
            url: None,
        }
    }
    /// Render a native framework view once, without recompiling its output as a template.
    pub fn view(view: laravel::view::View) -> Result<Self, Error> {
        Ok(Self::new(view.render()?.into_string()))
    }
    /// Reference an existing image without caching metadata or dispatching a capture.
    pub fn url(url: &str) -> Result<Self, Error> {
        Ok(Self {
            html: String::new(),
            options: None,
            url: Some(http_url(url)?),
        })
    }
    /// Override the complete capture settings.
    pub fn options(mut self, options: ImageOptions) -> Self {
        self.options = Some(options);
        self
    }
    /// Render an inert template, consumed by [`crate::OgImage::prepare`].
    pub fn render(&self) -> Result<String, Error> {
        if let Some(url) = &self.url {
            return Ok(format!(
                "<template data-og-image data-og-url=\"{}\"></template>",
                html_escape::encode_double_quoted_attribute(url.as_str())
            ));
        }
        let attrs = if let Some(o) = &self.options {
            o.validate()?;
            format!(
                " data-og-width=\"{}\" data-og-height=\"{}\" data-og-scale=\"{}\" data-og-format=\"{}\" data-og-quality=\"{}\"",
                o.width,
                o.height,
                o.scale,
                o.format.extension(),
                o.quality.map(|q| q.to_string()).unwrap_or_default()
            )
        } else {
            String::new()
        };
        Ok(format!(
            "<template data-og-image{attrs}>{}</template>",
            self.html
        ))
    }
}

pub(crate) fn http_url(value: &str) -> Result<Url, Error> {
    let url = Url::parse(value).map_err(|e| Error::Invalid(e.to_string()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Invalid(
            "expected an HTTP(S) URL without credentials".into(),
        ));
    }
    Ok(url)
}

fn selector(value: &str) -> Result<Selector, Error> {
    Selector::parse(value).map_err(|e| Error::Invalid(e.to_string()))
}

pub(crate) fn with_fallback(html: &str, fallback: Option<&Template>) -> Result<String, Error> {
    if let Some(fallback) = fallback
        && !has_template(html)?
        && let Some(index) = html.to_ascii_lowercase().rfind("</body>")
    {
        let template = fallback.render()?;
        return Ok(format!("{}{template}{}", &html[..index], &html[index..]));
    }
    Ok(html.into())
}

pub(crate) fn has_template(html: &str) -> Result<bool, Error> {
    Ok(Html::parse_document(html)
        .select(&selector("template[data-og-image]")?)
        .next()
        .is_some())
}

pub(crate) fn direct_url(html: &str) -> Result<Option<Url>, Error> {
    let document = Html::parse_document(html);
    document
        .select(&selector("template[data-og-image]")?)
        .next()
        .and_then(|element| element.value().attr("data-og-url"))
        .map(http_url)
        .transpose()
}

fn clean_document(html: &str) -> Result<Html, Error> {
    let mut document = Html::parse_document(html);
    let social =
        selector("meta[property='og:image'],meta[name='twitter:image'],meta[name='twitter:card']")?;
    let nodes: Vec<_> = document.select(&social).map(|node| node.id()).collect();
    for id in nodes {
        if let Some(mut node) = document.tree.get_mut(id) {
            node.detach();
        }
    }
    Ok(document)
}

pub(crate) fn extract(
    html: &str,
    defaults: &ImageOptions,
) -> Result<Option<(String, ImageOptions, String)>, Error> {
    let document = clean_document(html)?;
    let head = document
        .select(&selector("head")?)
        .next()
        .map(|h| h.inner_html())
        .unwrap_or_default();
    let Some(element) = document
        .select(&selector("template[data-og-image]")?)
        .next()
    else {
        return Ok(None);
    };
    let mut o = defaults.clone();
    for (attribute, target) in [
        ("data-og-width", &mut o.width),
        ("data-og-height", &mut o.height),
        ("data-og-scale", &mut o.scale),
    ] {
        if let Some(value) = element.value().attr(attribute) {
            *target = value
                .parse()
                .map_err(|_| Error::Invalid(format!("invalid {attribute}")))?;
        }
    }
    if let Some(format) = element.value().attr("data-og-format") {
        o.format = Format::parse(format)?;
    }
    if let Some(quality) = element.value().attr("data-og-quality") {
        o.quality = if quality.is_empty() {
            None
        } else {
            Some(
                quality
                    .parse()
                    .map_err(|_| Error::Invalid("invalid quality".into()))?,
            )
        };
    }
    o.validate()?;
    Ok(Some((element.inner_html(), o, head)))
}

pub(crate) fn preview(
    page_url: &Url,
    head: &str,
    content: &str,
    o: &ImageOptions,
) -> Result<String, Error> {
    Ok(laravel::view::view("og-image::screenshot", laravel::view::data! {
        page_url => page_url.as_str(), head => head, content => content, width => o.width, height => o.height
    }).render()?.into_string())
}

pub(crate) fn social_tags(html: &str, url: &str) -> Result<String, Error> {
    let html = clean_document(html)?.html();
    let tags = format!(
        "<meta property=\"og:image\" content=\"{}\"><meta name=\"twitter:image\" content=\"{}\"><meta name=\"twitter:card\" content=\"summary_large_image\">",
        html_escape::encode_double_quoted_attribute(url),
        html_escape::encode_double_quoted_attribute(url)
    );
    let lower = html.to_ascii_lowercase();
    if let Some(index) = lower.find("</head>") {
        Ok(format!("{}{tags}{}", &html[..index], &html[index..]))
    } else {
        Ok(format!("{tags}{html}"))
    }
}

pub(crate) fn filename_format(filename: &str) -> Result<Format, Error> {
    let Some((hash, extension)) = filename.split_once('.') else {
        return Err(Error::NotFound);
    };
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::NotFound);
    }
    Format::parse(extension)
}
