use laravel::hash::PasswordHash;
use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PanelUser {
    pub id: u64,
    pub username: String,
    pub name: String,
    pub role: String,
    #[serde(skip)]
    pub password_hash: Option<PasswordHash>,
    #[serde(skip)]
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    #[serde(skip)]
    pub totp_recovery_hashes: Option<String>,
    pub last_login_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
