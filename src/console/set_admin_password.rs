use laravel::console::{Console, command};

use crate::http::handlers::setup as setup_handler;
use crate::services::setup;

/// Set the local panel password for a user (creates the admin when missing).
///
/// The password is read from the PANEL_BOOTSTRAP_PASSWORD environment
/// variable so it never appears in process arguments.
#[command("panel:set-password")]
async fn set_admin_password(console: &mut Console, username: String) -> laravel::Result<u8> {
    let password = std::env::var("PANEL_BOOTSTRAP_PASSWORD").unwrap_or_default();

    if !setup::valid_username(&username) {
        console.error("Username tidak valid.");
        return Ok(1);
    }
    if password.len() < 8 {
        console.error("PANEL_BOOTSTRAP_PASSWORD belum diatur atau kurang dari 8 karakter.");
        return Ok(1);
    }

    setup_handler::set_password(&username, &password).await?;
    console.line(format!("Password panel untuk {username} diperbarui."));
    Ok(0)
}
