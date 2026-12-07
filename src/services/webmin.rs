use laravel::http::client::{self, reqwest};
use laravel::stream::TryStreamExt;

use crate::config::services::Webmin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginOutcome {
    Success,
    TwoFactorRequired,
    InvalidCredentials,
    Unavailable,
}

/// Verifies credentials against the running Webmin instance.
///
/// Webmin is the source of truth for passwords and 2FA, so the panel never
/// stores them itself. A successful login is detected by the `sid` session
/// cookie that Webmin sets after `session_login.cgi` accepts the credentials.
pub async fn verify_login(
    config: &Webmin,
    username: &str,
    password: &str,
    twofactor: Option<&str>,
) -> laravel::Result<LoginOutcome> {
    let login_url = format!("{}/session_login.cgi", config.url.trim_end_matches('/'));

    let page = client::get(&login_url)
        .configure_transport(no_redirect_no_verify)
        .await?;

    let cookies = cookie_pairs(page.headers());

    let mut fields = vec![
        ("user", username),
        ("pass", password),
        ("save", "0"),
        ("page", "/"),
    ];

    match twofactor.filter(|token| !token.is_empty()) {
        Some(token) => fields.push(("twofactor", token)),
        // The probe makes Webmin verify the password but refuse to finish the
        // login when the account has 2FA, so "wrong password" can be told apart
        // from "token required" without guessing from the error page.
        None => fields.push(("twofprobe", "1")),
    }

    let response = client::post(&login_url)
        .configure_transport(no_redirect_no_verify)
        .header("Cookie", cookies)
        .header("Referer", &login_url)
        .form(fields)
        .stream()
        .await?;

    let status = response.status().as_u16();
    let started = session_started(response.headers());
    let location = response.header("location").map(str::to_owned);

    // Webmin's Perl server closes the TLS connection without close_notify, so
    // the last read errors out even though the body arrived intact.
    let mut body = String::new();
    let mut chunks = response.chunks();
    while let Ok(Some(chunk)) = chunks.try_next().await {
        body.push_str(&String::from_utf8_lossy(&chunk));
    }

    let outcome = if started {
        LoginOutcome::Success
    } else if body.contains("Two-factor authentication is required")
        || location
            .as_deref()
            .is_some_and(|location| location.contains("twofactor_msg"))
        || two_factor_failed(&body)
    {
        LoginOutcome::TwoFactorRequired
    } else if status >= 500 {
        LoginOutcome::Unavailable
    } else {
        LoginOutcome::InvalidCredentials
    };

    tracing::info!(status, ?outcome, "webmin login check");

    Ok(outcome)
}

fn no_redirect_no_verify(transport: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    transport
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::none())
}

fn cookie_pairs(headers: &reqwest::header::HeaderMap) -> String {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .collect::<Vec<_>>()
        .join("; ")
}

fn session_started(headers: &reqwest::header::HeaderMap) -> bool {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| value.trim_start().starts_with("sid="))
}

/// The same words appear in Webmin's JavaScript translation dictionary, which
/// ends with the `$1` placeholder; the rendered error does not.
fn two_factor_failed(body: &str) -> bool {
    body.contains("Two-factor authentication failed")
        && !body.contains("Two-factor authentication failed : $1")
}
