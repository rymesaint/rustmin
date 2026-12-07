use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{fail2ban, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (jails, raw_local) = tokio::join!(fail2ban::jails(), fail2ban::read_local());

    inertia::render(
        "Fail2ban",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            available => fail2ban::available(),
            jails,
            rawLocal => raw_local,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct JailIpForm {
    #[validate(required)]
    pub jail: String,
    #[validate(required)]
    pub ip: String,
}

pub async fn ban(session: Session, Valid(form): Valid<JailIpForm>) -> laravel::Result<Redirect> {
    let jail = form.jail.trim().to_string();
    let ip = form.ip.trim().to_string();
    if !fail2ban::valid_jail(&jail) || !fail2ban::valid_ip(&ip) {
        invalid!(ip => "Jail atau alamat IP tidak valid.");
    }

    let ok = fail2ban::ban(&jail, &ip).await;
    tracing::info!(actor = %actor(&session), jail, ip, ok, "fail2ban ban");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{ip} diblokir di jail {jail}."))),
        false => invalid!(ip => "Pemblokiran gagal."),
    }
}

pub async fn unban(session: Session, Valid(form): Valid<JailIpForm>) -> laravel::Result<Redirect> {
    let jail = form.jail.trim().to_string();
    let ip = form.ip.trim().to_string();
    if !fail2ban::valid_jail(&jail) || !fail2ban::valid_ip(&ip) {
        invalid!(ip => "Jail atau alamat IP tidak valid.");
    }

    let ok = fail2ban::unban(&jail, &ip).await;
    tracing::info!(actor = %actor(&session), jail, ip, ok, "fail2ban unban");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{ip} dibuka blokirnya di jail {jail}."))),
        false => invalid!(ip => "Pembukaan blokir gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct JailSettingForm {
    #[validate(required)]
    pub jail: String,
    #[validate(required)]
    pub key: String,
    #[validate(required)]
    pub value: String,
}

pub async fn set_setting(session: Session, Valid(form): Valid<JailSettingForm>) -> laravel::Result<Redirect> {
    let jail = form.jail.trim().to_string();
    let key = form.key.trim().to_string();
    let value = form.value.trim().to_string();

    if !(fail2ban::valid_jail(&jail) || jail == "DEFAULT") || !fail2ban::valid_setting(&key, &value) {
        invalid!(value => "Nama jail, kunci, atau nilai tidak valid.");
    }

    let ok = fail2ban::set_setting(&jail, &key, &value).await;
    tracing::info!(actor = %actor(&session), jail, key, value, ok, "fail2ban setting");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("{key} untuk jail {jail} disimpan dan Fail2Ban dimuat ulang."),
        )),
        false => invalid!(value => "Penyimpanan pengaturan gagal (divalidasi fail2ban-client -t)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveLocalForm {
    #[validate(required)]
    pub content: String,
}

pub async fn save_local(session: Session, Valid(form): Valid<SaveLocalForm>) -> laravel::Result<Redirect> {
    let ok = fail2ban::write_local(&form.content).await;
    tracing::info!(actor = %actor(&session), ok, "fail2ban jail.local save");

    match ok {
        true => Ok(Redirect::back().with("status", "jail.local disimpan dan Fail2Ban dimuat ulang.")),
        false => invalid!(content => "Penyimpanan gagal (divalidasi fail2ban-client -t)."),
    }
}

pub async fn reload(session: Session) -> laravel::Result<Redirect> {
    let ok = fail2ban::reload().await;
    tracing::info!(actor = %actor(&session), ok, "fail2ban reload");

    match ok {
        true => Ok(Redirect::back().with("status", "Fail2Ban dimuat ulang.")),
        false => Ok(Redirect::back().with("status", "Reload gagal.")),
    }
}
