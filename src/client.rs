use std::fmt;
use std::net::IpAddr;

use laravel::http::{Request, client};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::TurnstileConfig;
use crate::error::TurnstileError;

/// Cloudflare's endpoint for verifying a Turnstile token.
pub const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// The form field the widget fills with its token.
pub const RESPONSE_FIELD: &str = "cf-turnstile-response";

/// The longest token Cloudflare issues. Longer values are rejected without asking Cloudflare.
pub const MAX_TOKEN_LENGTH: usize = 2048;

/// The message a [`SiteverifyResponse`] carries when Cloudflare answers with an empty body.
pub const UNKNOWN_ERROR_MESSAGE: &str = "Unknown error occurred, please try again";

/// Cloudflare's answer to a siteverify request.
///
/// See Cloudflare's [server-side validation](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/)
/// guide for what each field holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteverifyResponse {
    /// Whether the token is valid.
    pub success: bool,

    /// Cloudflare's error codes, such as `invalid-input-response` or `timeout-or-duplicate`.
    #[serde(rename = "error-codes", default)]
    pub error_codes: Vec<String>,

    /// When the challenge was solved, as an ISO 8601 timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge_ts: Option<String>,

    /// The hostname of the page the challenge was solved on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,

    /// The action name the widget was rendered with, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,

    /// The customer data the widget was rendered with, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cdata: Option<String>,

    /// Extra data Cloudflare adds, such as whether the token was ephemeral.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,

    /// A message this crate adds when Cloudflare's answer was empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl SiteverifyResponse {
    /// A failed response with one of Cloudflare's error codes, for tokens rejected before any
    /// request is sent.
    pub fn rejected(error_code: &str) -> Self {
        Self {
            success: false,
            error_codes: vec![error_code.to_owned()],
            ..Self::default()
        }
    }

    /// The failed response used when Cloudflare answers with an empty body.
    pub fn unknown() -> Self {
        Self {
            success: false,
            message: Some(UNKNOWN_ERROR_MESSAGE.to_owned()),
            ..Self::default()
        }
    }
}

/// A client for Cloudflare's siteverify endpoint.
///
/// The service provider registers one built from [`TurnstileConfig`], so a handler can take it
/// as `Inject<Turnstile>`. You can also build one yourself:
///
/// ```no_run
/// use laravel_turnstile::Turnstile;
///
/// # async fn check(token: &str) -> Result<(), laravel_turnstile::TurnstileError> {
/// let response = Turnstile::new("1x0000000000000000000000000000000AA")
///     .validate(Some(token))
///     .await?;
///
/// if !response.success {
///     // The visitor didn't pass the challenge...
/// }
/// # Ok(())
/// # }
/// ```
///
/// Requests go through `laravel::http::client`, so `client::fake()` intercepts them in tests.
#[derive(Clone)]
pub struct Turnstile {
    secret_key: Option<String>,
    url: String,
}

impl Turnstile {
    /// A client that sends `secret_key` to Cloudflare.
    pub fn new(secret_key: impl Into<String>) -> Self {
        Self {
            secret_key: Some(secret_key.into()),
            url: SITEVERIFY_URL.to_owned(),
        }
    }

    /// A client using the secret key from `config`. Validating fails with
    /// [`TurnstileError::MissingSecretKey`] when the key isn't set.
    pub fn from_config(config: &TurnstileConfig) -> Self {
        Self {
            secret_key: config.secret_key.clone().filter(|key| !key.is_empty()),
            url: SITEVERIFY_URL.to_owned(),
        }
    }

    /// A client using the running application's `turnstile` configuration.
    ///
    /// # Errors
    ///
    /// Returns [`TurnstileError::NotConfigured`] when the application doesn't register
    /// [`TurnstileServiceProvider`](crate::TurnstileServiceProvider).
    ///
    /// # Panics
    ///
    /// Panics when called outside a running application.
    pub fn from_app() -> Result<Self, TurnstileError> {
        let config = laravel::config();
        let section = config
            .get::<TurnstileConfig>()
            .ok_or(TurnstileError::NotConfigured)?;

        Ok(Self::from_config(section))
    }

    /// Sends tokens to `url` instead of Cloudflare's siteverify endpoint.
    #[must_use]
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// The URL tokens are sent to.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Asks Cloudflare whether `token` is valid.
    ///
    /// A missing or blank token, or one longer than [`MAX_TOKEN_LENGTH`], fails with
    /// `missing-input-response` or `invalid-input-response` without a request to Cloudflare, so
    /// empty or oversized submissions cost nothing.
    ///
    /// # Errors
    ///
    /// Returns a [`TurnstileError`] when the secret key isn't set, the request fails, Cloudflare
    /// answers with a non-2xx status, or its answer isn't JSON. A rejected token isn't an
    /// error: check [`SiteverifyResponse::success`].
    pub async fn validate(
        &self,
        token: Option<&str>,
    ) -> Result<SiteverifyResponse, TurnstileError> {
        self.validate_from(token, None).await
    }

    /// Asks Cloudflare whether `token` is valid, and passes the visitor's IP address along as
    /// Cloudflare recommends. An unspecified address such as `0.0.0.0` isn't sent.
    ///
    /// # Errors
    ///
    /// Fails as [`validate`](Self::validate) does.
    pub async fn validate_from(
        &self,
        token: Option<&str>,
        remote_ip: Option<IpAddr>,
    ) -> Result<SiteverifyResponse, TurnstileError> {
        let secret = self
            .secret_key
            .as_deref()
            .ok_or(TurnstileError::MissingSecretKey)?;

        let token = match token.map(str::trim) {
            None | Some("") => return Ok(SiteverifyResponse::rejected("missing-input-response")),
            Some(token) if token.len() > MAX_TOKEN_LENGTH => {
                return Ok(SiteverifyResponse::rejected("invalid-input-response"));
            }
            Some(token) => token,
        };

        let mut body = json!({ "secret": secret, "response": token });

        if let Some(ip) = remote_ip.filter(|ip| !ip.is_unspecified()) {
            body["remoteip"] = json!(ip.to_string());
        }

        let response = client::post(&self.url)
            .accept_json()
            .json(body)
            .await
            .map_err(TurnstileError::Connection)?;

        if !response.successful() {
            return Err(TurnstileError::UnexpectedStatus(response.status().as_u16()));
        }

        let body = response.text();

        if body.trim().is_empty() {
            return Ok(SiteverifyResponse::unknown());
        }

        let value: Value = serde_json::from_str(&body).map_err(TurnstileError::InvalidResponse)?;

        if is_empty(&value) {
            return Ok(SiteverifyResponse::unknown());
        }

        serde_json::from_value(value).map_err(TurnstileError::InvalidResponse)
    }

    /// Reads the `cf-turnstile-response` field from the request's body and validates it, sending
    /// the request's IP address along.
    ///
    /// # Errors
    ///
    /// Fails as [`validate`](Self::validate) does, and when the body can't be read.
    pub async fn validate_request(
        &self,
        request: &mut Request,
    ) -> laravel::Result<SiteverifyResponse> {
        let token = token_from(request).await?;

        Ok(self
            .validate_from(token.as_deref(), Some(request.ip()))
            .await?)
    }
}

/// Keeps the secret key out of logs and debug output.
impl fmt::Debug for Turnstile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Turnstile")
            .field(
                "secret_key",
                &self.secret_key.as_ref().map(|_| "[redacted]"),
            )
            .field("url", &self.url)
            .finish()
    }
}

/// Validates `token` with the running application's `turnstile` configuration.
///
/// This is the shortcut for `Turnstile::from_app()?.validate(token)`.
///
/// # Errors
///
/// Fails as [`Turnstile::from_app`] and [`Turnstile::validate`] do.
pub async fn validate(token: Option<&str>) -> Result<SiteverifyResponse, TurnstileError> {
    Turnstile::from_app()?.validate(token).await
}

/// Validates the request's `cf-turnstile-response` field with the running application's
/// `turnstile` configuration.
///
/// ```no_run
/// use laravel::http::Request;
/// use laravel::prelude::*;
///
/// pub async fn store(mut request: Request) -> laravel::Result<Redirect> {
///     let response = laravel_turnstile::validate_request(&mut request).await?;
///
///     if !response.success {
///         // The visitor didn't pass the challenge...
///     }
///
///     Ok(Redirect::back())
/// }
/// ```
///
/// # Errors
///
/// Fails as [`Turnstile::validate_request`] does.
pub async fn validate_request(request: &mut Request) -> laravel::Result<SiteverifyResponse> {
    Turnstile::from_app()?.validate_request(request).await
}

#[laravel::input]
#[validate(anyone)]
struct TokenInput {
    #[serde(rename = "cf-turnstile-response")]
    token: Option<String>,
}

async fn token_from(request: &mut Request) -> laravel::Result<Option<String>> {
    request.load_input().await?;

    Ok(request.parse::<TokenInput>()?.token)
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(map) => map.is_empty(),
        Value::Array(list) => list.is_empty(),
        _ => false,
    }
}
