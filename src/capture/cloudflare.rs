use crate::{Error, GenerationMetadata};
use laravel::{http::client, time::ToSpan};
use serde_json::{Value, json};
use std::{fmt, time::Duration};
use url::Url;

/// Cloudflare Browser Run's HTTP screenshot API. Debug output redacts the bearer token.
#[derive(Clone)]
pub struct CloudflareCapture {
    endpoint: Url,
    token: String,
}

impl fmt::Debug for CloudflareCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudflareCapture")
            .field("endpoint", &self.endpoint)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

impl CloudflareCapture {
    /// Use Cloudflare's account-scoped screenshot endpoint.
    ///
    /// # Errors
    /// Returns [`Error::Invalid`] for an invalid account ID or bearer token.
    pub fn new(account_id: &str, api_token: impl Into<String>) -> Result<Self, Error> {
        if account_id.is_empty()
            || !account_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(Error::Invalid("invalid account ID".into()));
        }
        Self::at_endpoint(
            &format!(
                "https://api.cloudflare.com/client/v4/accounts/{account_id}/browser-rendering/screenshot"
            ),
            api_token,
        )
    }

    /// Use an explicitly trusted endpoint, for a local fixture or an application proxy.
    ///
    /// # Errors
    /// Returns an error for an invalid HTTP(S) URL or bearer token.
    pub fn at_endpoint(endpoint: &str, api_token: impl Into<String>) -> Result<Self, Error> {
        let token = api_token.into();
        if token.is_empty() || token.contains(['\r', '\n']) {
            return Err(Error::Invalid("missing or invalid API token".into()));
        }
        Ok(Self {
            endpoint: crate::template::http_url(endpoint)?,
            token,
        })
    }

    pub(super) async fn capture(&self, metadata: &GenerationMetadata) -> Result<Vec<u8>, Error> {
        let options = &metadata.options;
        let mut screenshot = json!({"type": options.format.extension(), "fullPage": false});
        if let Some(quality) = options.quality {
            screenshot["quality"] = quality.into();
        }
        let body = json!({
            "html": metadata.html,
            "viewport": {
                "width": options.width,
                "height": options.height,
                "deviceScaleFactor": options.scale,
            },
            "screenshotOptions": screenshot,
            "gotoOptions": {"waitUntil": "networkidle0"},
        });
        let response = client::post(self.endpoint.as_str())
            .token(&self.token)
            .timeout(90.seconds())
            .configure_transport(|transport| {
                transport.redirect(client::reqwest::redirect::Policy::none())
            })
            .json(&body)
            .await
            .map_err(|error| Error::Framework(error.into()))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response.bytes().to_vec());
        }
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());
        let body = response.text();
        let message = body.to_ascii_lowercase();
        let rate_limited = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|body| {
                body.get("errors")?.as_array().map(|errors| {
                    errors
                        .iter()
                        .any(|error| error.get("code").and_then(Value::as_u64) == Some(2001))
                })
            })
            .unwrap_or(false);
        let delay = if message.contains("time limit exceeded") {
            3600
        } else if status.as_u16() == 429
            || rate_limited
            || message.contains("rate limit exceeded")
            || status.is_server_error()
        {
            60
        } else {
            // Provider bodies can echo request HTML and credentials; retain only the status.
            return Err(Error::Provider {
                status: status.as_u16(),
            });
        };
        Err(Error::RetryAfter(Duration::from_secs(
            retry_after.unwrap_or(delay).max(1),
        )))
    }
}
