use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct VirtualServer {
    pub id: u64,
    pub domain: String,
    pub username: String,
    pub server_type: String,
    pub parent_domain: Option<String>,
    pub target_domain: Option<String>,
    pub pool_id: String,
    pub home: String,
    pub html_dir: String,
    pub ip_address: String,
    pub features: String,
    pub webserver: String,
    pub description: String,
    pub php_version: String,
    pub php_mode: String,
    pub fpm_mode: String,
    pub php_ini: String,
    pub php_log_enabled: bool,
    pub ssl_enabled: bool,
    pub ssl_expiry: Option<String>,
    pub disabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
