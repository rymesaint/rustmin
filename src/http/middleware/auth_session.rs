use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::services::settings;

#[middleware]
pub async fn require_panel_session(request: Request, next: Next) -> laravel::Result<Response> {
    let signed_in = request.session()?.get::<String>("panel_username").is_some();

    if !signed_in {
        return Ok(Redirect::to("/login").into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_ip_allowed(request: Request, next: Next) -> laravel::Result<Response> {
    let allowlist = settings::ip_allowlist().await;

    if !settings::ip_allowed(request.ip(), &allowlist) {
        laravel::abort!(403);
    }

    Ok(next.run(request).await)
}
