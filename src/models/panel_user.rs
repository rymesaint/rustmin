use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PanelUser {
    pub id: u64,
    pub username: String,
    pub name: String,
    pub role: String,
    pub last_login_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
