use laravel::db;
use laravel::prelude::*;
use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct LoginSession {
    pub id: String,
    pub ip_address: String,
    pub user_agent: String,
    pub last_activity: String,
    pub current: bool,
}

fn payload_user_id(payload: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    value.get("panel_user_id")?.as_u64()
}

pub async fn for_user(user_id: u64, current_session_id: &str, lifetime_minutes: u64) -> Vec<LoginSession> {
    let cutoff = laravel::now().minus((lifetime_minutes as i64).minutes()).timestamp();
    let rows = match db::query!(
        "SELECT id, ip_address, user_agent, payload, last_activity FROM sessions WHERE last_activity >= {cutoff} ORDER BY last_activity DESC LIMIT 200"
    )
    .select()
    .await
    {
        Ok(rows) => rows,
        Err(_) => return Vec::new(),
    };

    let mut result = Vec::new();
    for row in rows {
        let payload: String = row.try_get("payload").unwrap_or_default();
        if payload_user_id(&payload) != Some(user_id) {
            continue;
        }
        let id: String = row.try_get("id").unwrap_or_default();
        result.push(LoginSession {
            current: id == current_session_id,
            ip_address: row.try_get("ip_address").unwrap_or_default(),
            user_agent: row.try_get("user_agent").unwrap_or_default(),
            last_activity: row
                .try_get::<laravel::time::Timestamp>("last_activity")
                .map(|t| t.to_string())
                .unwrap_or_default(),
            id,
        });
    }

    result
}

pub async fn delete_session(session_id: &str, user_id: u64, current_session_id: &str) -> bool {
    if session_id.is_empty() || session_id == current_session_id {
        return false;
    }

    let row = match db::query!("SELECT payload FROM sessions WHERE id = {session_id}")
        .select_one()
        .await
    {
        Ok(Some(row)) => row,
        _ => return false,
    };
    let payload: String = row.try_get("payload").unwrap_or_default();
    if payload_user_id(&payload) != Some(user_id) {
        return false;
    }

    let deleted = db::query!("DELETE FROM sessions WHERE id = {session_id}")
        .delete()
        .await;

    deleted.unwrap_or(0) > 0
}
