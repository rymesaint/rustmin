use laravel::crypt;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::models::PanelUser;
use crate::services::{settings, totp};

const PENDING_LOGIN: &str = "pending_login";
const MAX_TWO_FACTOR_ATTEMPTS: u8 = 5;

#[derive(Serialize, Deserialize)]
struct PendingLogin {
    user_id: u64,
    attempts: u8,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, max_length(255))]
    pub username: String,
    #[validate(required)]
    pub password: Password,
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

pub async fn login(session: Session, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();
    let user = PanelUser::first_where(PanelUser::username.eq(&username)).await?;

    let password_ok = match &user {
        Some(user) => match &user.password_hash {
            Some(hash) => hash::check(&form.password, hash).await,
            None => false,
        },
        None => false,
    };

    if !password_ok {
        invalid!(password => "Username atau password salah.");
    }

    sign_in(&session, user.expect("signed-in user exists")).await
}

pub async fn show_two_factor(session: Session) -> laravel::Result<Response> {
    if session.get::<String>(PENDING_LOGIN).is_none() {
        return Ok(Redirect::to("/login").into_response());
    }

    Ok(inertia::render("auth/TwoFactor", props! {}).into_response())
}

pub async fn verify_two_factor(session: Session, Valid(form): Valid<TwoFactor>) -> laravel::Result<Redirect> {
    let Some(encrypted) = session.get::<String>(PENDING_LOGIN) else {
        return Ok(Redirect::to("/login"));
    };

    let mut pending: PendingLogin = crypt::decrypt(&encrypted)?;

    let Some(user) = PanelUser::first_where(PanelUser::id.eq(pending.user_id)).await? else {
        session.forget(PENDING_LOGIN);
        return Ok(Redirect::to("/login"));
    };

    let code = form.twofactor.trim().to_string();
    if verify_second_factor(&user, &code).await {
        session.forget(PENDING_LOGIN);
        return finalize_sign_in(&session, user).await;
    }

    pending.attempts += 1;
    if pending.attempts >= MAX_TWO_FACTOR_ATTEMPTS {
        session.forget(PENDING_LOGIN);
    } else {
        session.put(PENDING_LOGIN, crypt::encrypt(pending)?);
    }

    invalid!(twofactor => "Kode salah atau kedaluwarsa.")
}

async fn verify_second_factor(user: &PanelUser, code: &str) -> bool {
    if user.totp_enabled
        && let Some(encrypted_secret) = &user.totp_secret
        && let Ok(secret) = crypt::decrypt_string(encrypted_secret)
        && totp::verify_code(&secret, code, totp::now_timestamp())
    {
        return true;
    }

    // Recovery code: cocokkan dengan hash yang tersimpan, lalu hanguskan.
    let Some(stored) = &user.totp_recovery_hashes else {
        return false;
    };
    let normalized = code.trim().to_uppercase().replace(['-', ' '], "");
    for line in stored.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if hash::check(normalized.as_str(), line).await {
            let remaining: Vec<&str> = stored
                .lines()
                .map(str::trim)
                .filter(|candidate| !candidate.is_empty() && *candidate != line)
                .collect();
            let mut user = user.clone();
            let joined = if remaining.is_empty() {
                None
            } else {
                Some(remaining.join("\n"))
            };
            let _ = update!(user {
                totp_recovery_hashes: joined
            })
            .await;
            return true;
        }
    }

    false
}

pub async fn logout(session: Session) -> laravel::Result<Redirect> {
    session.invalidate()?;

    Ok(Redirect::to("/login"))
}

pub async fn sign_in(session: &Session, user: PanelUser) -> laravel::Result<Redirect> {
    if user.totp_enabled && user.totp_secret.is_some() {
        let pending = PendingLogin {
            user_id: user.id,
            attempts: 0,
        };
        session.put(PENDING_LOGIN, crypt::encrypt(pending)?);
        return Ok(Redirect::to("/login/two-factor"));
    }

    finalize_sign_in(session, user).await
}

async fn finalize_sign_in(session: &Session, user: PanelUser) -> laravel::Result<Redirect> {
    // Bila kewajiban 2FA global aktif tapi user belum enroll, tetap izinkan
    // masuk agar tidak terkunci; Settings menampilkan peringatan enroll.
    let _ = settings::require_2fa().await;

    let mut user = user;
    update!(user {
        last_login_at: laravel::now()
    })
    .await?;

    session.regenerate()?;
    session.forget(PENDING_LOGIN);
    session.put("panel_username", user.username.clone());
    session.put("panel_user_id", user.id);

    Ok(Redirect::to("/"))
}
