use crate::{Error, Format, ImageOptions};
use scraper::{Html, Selector};
use url::Url;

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
    ///
    /// # Errors
    /// Returns the framework error if rendering the view fails.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the template takes over the view's rendering workflow"
    )]
    pub fn view(view: laravel::view::View) -> Result<Self, Error> {
        Ok(Self::new(view.render()?.into_string()))
    }
    /// Reference an existing image without caching metadata or dispatching a capture.
    ///
    /// # Errors
    /// Returns an error unless the URL is absolute HTTP(S) without credentials.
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
    ///
    /// # Errors
    /// Returns [`Error::Invalid`] if overridden image settings are invalid.
    pub fn render(&self) -> Result<String, Error> {
        if let Some(url) = &self.url {
            return Ok(format!(
                "<template data-og-image data-og-url=\"{}\"></template>",
                html_escape::encode_double_quoted_attribute(url.as_str())
            ));
        }
        let attrs = if let Some(options) = &self.options {
            options.validate()?;
            format!(
                " data-og-width=\"{}\" data-og-height=\"{}\" data-og-scale=\"{}\" data-og-format=\"{}\" data-og-quality=\"{}\"",
                options.width,
                options.height,
                options.scale,
                options.format.extension(),
                options
                    .quality
                    .map_or_else(String::new, |quality| quality.to_string())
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
    let url = Url::parse(value)?;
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
    Selector::parse(value).map_err(|error| Error::Invalid(error.to_string()))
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
        .map_or_else(String::new, |head| head.inner_html());
    let Some(element) = document
        .select(&selector("template[data-og-image]")?)
        .next()
    else {
        return Ok(None);
    };
    let mut options = *defaults;
    for (attribute, target) in [
        ("data-og-width", &mut options.width),
        ("data-og-height", &mut options.height),
        ("data-og-scale", &mut options.scale),
    ] {
        if let Some(value) = element.value().attr(attribute) {
            *target = value
                .parse()
                .map_err(|source| Error::Attribute { attribute, source })?;
        }
    }
    if let Some(format) = element.value().attr("data-og-format") {
        options.format = format.parse()?;
    }
    if let Some(quality) = element.value().attr("data-og-quality") {
        options.quality = if quality.is_empty() {
            None
        } else {
            Some(quality.parse().map_err(|source| Error::Attribute {
                attribute: "data-og-quality",
                source,
            })?)
        };
    }
    options.validate()?;
    Ok(Some((element.inner_html(), options, head)))
}

pub(crate) fn preview(
    page_url: &Url,
    head: &str,
    content: &str,
    options: &ImageOptions,
) -> Result<String, Error> {
    Ok(laravel::view::view("og-image::screenshot", laravel::view::data! {
        page_url => page_url.as_str(), head => head, content => content, width => options.width, height => options.height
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
    extension.parse().map_err(|_| Error::NotFound)
}
