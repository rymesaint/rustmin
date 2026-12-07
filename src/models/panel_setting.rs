use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PanelSetting {
    pub id: u64,
    pub key: String,
    #[serde(skip)]
    pub value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
