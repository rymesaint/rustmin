use laravel::config::Section;
use laravel::crypt;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::config::services::Webmin;
use crate::models::PanelUser;
use crate::services::settings;
use crate::services::webmin::{self, LoginOutcome};

const PENDING_LOGIN: &str = "pending_login";
const MAX_TWO_FACTOR_ATTEMPTS: u8 = 5;

#[derive(Serialize, Deserialize)]
struct PendingLogin {
    username: String,
    password: String,
    attempts: u8,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, max_length(255))]
    pub username: String,
    #[validate(required)]
    pub password: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactor {
    #[validate(required)]
    pub twofactor: String,
}

pub async fn show() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn login(
    webmin: Section<Webmin>,
    session: Session,
    Valid(form): Valid<Login>,
) -> laravel::Result<Redirect> {
    match webmin::verify_login(&webmin, &form.username, &form.password, None).await? {
        LoginOutcome::Success => {
            if settings::require_2fa().await && !settings::user_has_totp(&form.username).await {
                invalid!(username => "Akun ini wajib memakai 2FA, tetapi belum mengaktifkannya. Aktifkan TOTP dulu di pengaturan akun server, atau nonaktifkan kewajiban 2FA di Pengaturan.");
            }

            sign_in(&session, &form.username).await
        }
        LoginOutcome::TwoFactorRequired => {
            let pending = PendingLogin {
                username: form.username,
                password: form.password,
                attempts: 0,
            };

            session.put(PENDING_LOGIN, crypt::encrypt(pending)?);

            Ok(Redirect::to("/login/two-factor"))
        }
        LoginOutcome::Unavailable => {
            invalid!(username => "Server autentikasi tidak merespons. Coba lagi sebentar lagi.")
        }
        LoginOutcome::InvalidCredentials => {
            invalid!(username => "Username atau password salah.")
        }
    }
}

pub async fn show_two_factor(session: Session) -> laravel::Result<Response> {
    if session.get::<String>(PENDING_LOGIN).is_none() {
        return Ok(Redirect::to("/login").into_response());
    }

    Ok(inertia::render("auth/TwoFactor", props! {}).into_response())
}

pub async fn verify_two_factor(
    webmin: Section<Webmin>,
    session: Session,
    Valid(form): Valid<TwoFactor>,
) -> laravel::Result<Redirect> {
    let Some(encrypted) = session.get::<String>(PENDING_LOGIN) else {
        return Ok(Redirect::to("/login"));
    };

    let mut pending: PendingLogin = crypt::decrypt(&encrypted)?;

    let outcome = webmin::verify_login(
        &webmin,
        &pending.username,
        &pending.password,
        Some(&form.twofactor),
    )
    .await?;

    if let LoginOutcome::Success = outcome {
        session.forget(PENDING_LOGIN);

        return sign_in(&session, &pending.username).await;
    }

    if let LoginOutcome::Unavailable = outcome {
        invalid!(twofactor => "Server autentikasi tidak merespons. Coba lagi sebentar lagi.");
    }

    pending.attempts += 1;

    if pending.attempts >= MAX_TWO_FACTOR_ATTEMPTS {
        session.forget(PENDING_LOGIN);
    } else {
        session.put(PENDING_LOGIN, crypt::encrypt(pending)?);
    }

    invalid!(twofactor => "Kode 2FA salah atau kedaluwarsa.")
}

pub async fn logout(session: Session) -> laravel::Result<Redirect> {
    session.invalidate()?;

    Ok(Redirect::to("/login"))
}

async fn sign_in(session: &Session, username: &str) -> laravel::Result<Redirect> {
    let user = match PanelUser::first_where(PanelUser::username.eq(username)).await? {
        Some(user) => user,
        None => {
            create!(PanelUser {
                username: username,
                name: username,
                role: "admin",
            })
            .await?
        }
    };

    let mut user = user;
    update!(user { last_login_at: laravel::now() }).await?;

    session.regenerate()?;
    session.put("webmin_user", username);
    session.put("panel_user_id", user.id);

    Ok(Redirect::to("/"))
}
