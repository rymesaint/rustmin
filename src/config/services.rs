use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Accounts live in this project's own database, not in Webmin's files.
///
/// Webmin (`https://127.0.0.1:8443`, bound to the same server) is still used
/// to verify credentials: it stays the source of truth for passwords and 2FA.
#[derive(Debug, Clone, Section)]
pub struct Webmin {
    #[env("WEBMIN_URL", default = "https://127.0.0.1:8443")]
    pub url: String,
}

/// This panel's own server settings, applied through the environment file
/// (see docs/WEBMIN-INTEGRATION.md). The upstream Webmin instance on port
/// 8443 is never reconfigured from here.
#[derive(Debug, Clone, Section)]
pub struct Panel {
    #[env("SERVER_HOST", default = "127.0.0.1")]
    pub server_host: String,
    #[env("SERVER_PORT", default = "8444")]
    pub server_port: String,
    #[env("APP_URL", default = "https://server.rumahmode.co.id")]
    pub app_url: String,
    #[env("LOG_LEVEL", default = "info")]
    pub log_level: String,
    #[env("SESSION_LIFETIME", default = "120")]
    pub session_lifetime: String,
}
