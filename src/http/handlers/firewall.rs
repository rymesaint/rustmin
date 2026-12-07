use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{firewall, system};

#[laravel::query]
#[derive(Serialize)]
pub struct FirewallFilters {
    pub table: Option<String>,
    pub family: Option<String>,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session, Query(filters): Query<FirewallFilters>) -> Page {
    let table = filters
        .table
        .clone()
        .filter(|table| firewall::valid_table(table))
        .unwrap_or_else(|| "filter".to_string());
    let family = if filters.family.as_deref() == Some("ipv6") {
        "ipv6"
    } else {
        "ipv4"
    };
    let chains = firewall::list(&table, family == "ipv6").await;

    inertia::render(
        "LinuxFirewall",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            table,
            family,
            chains,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct AddRuleForm {
    #[validate(required)]
    pub table: String,
    #[validate(required)]
    pub chain: String,
    #[validate(required)]
    pub target: String,
    #[validate(required)]
    pub proto: String,
    pub family: Option<String>,
    pub source: Option<String>,
    pub dport: Option<String>,
}

pub async fn add_rule(session: Session, Valid(form): Valid<AddRuleForm>) -> laravel::Result<Redirect> {
    let table = form.table.trim().to_string();
    let chain = form.chain.trim().to_uppercase();
    let target = form.target.trim().to_uppercase();
    let proto = form.proto.trim().to_lowercase();
    let source = form.source.unwrap_or_default().trim().to_string();
    let dport = form.dport.unwrap_or_default().trim().to_string();
    let ipv6 = form.family.as_deref() == Some("ipv6");

    if !firewall::valid_table(&table)
        || !firewall::valid_chain(&chain)
        || !firewall::valid_target(&target)
        || !firewall::valid_proto(&proto)
        || !firewall::valid_source(&source)
        || (form.family.is_some() && !matches!(form.family.as_deref(), Some("ipv4") | Some("ipv6")))
        || !firewall::valid_dport(&dport)
        || (!dport.is_empty() && proto != "tcp" && proto != "udp")
    {
        invalid!(chain => "Isian rule tidak valid.");
    }

    let ok = firewall::add_rule(&table, &chain, &target, &proto, &source, &dport, ipv6).await;
    tracing::info!(actor = %actor(&session), table, chain, target, proto, source, dport, ok, "iptables add rule");

    match ok {
        true => Ok(Redirect::back().with("status", "Rule ditambahkan.")),
        false => invalid!(chain => "Penambahan rule gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteRuleForm {
    #[validate(required)]
    pub table: String,
    #[validate(required)]
    pub chain: String,
    #[validate(required)]
    pub spec: String,
    pub family: Option<String>,
}

pub async fn delete_rule(session: Session, Valid(form): Valid<DeleteRuleForm>) -> laravel::Result<Redirect> {
    let table = form.table.trim().to_string();
    let chain = form.chain.trim().to_uppercase();
    let spec = form.spec.trim().to_string();
    let ipv6 = form.family.as_deref() == Some("ipv6");

    if !firewall::valid_table(&table)
        || !firewall::valid_chain(&chain)
        || !firewall::valid_spec(&spec)
        || (form.family.is_some() && !matches!(form.family.as_deref(), Some("ipv4") | Some("ipv6")))
    {
        invalid!(spec => "Rule tidak valid.");
    }

    let ok = firewall::delete_rule(&table, &chain, &spec, ipv6).await;
    tracing::info!(actor = %actor(&session), table, chain, ok, "iptables delete rule");

    match ok {
        true => Ok(Redirect::back().with("status", "Rule dihapus.")),
        false => invalid!(spec => "Penghapusan rule gagal (rule mungkin sudah berubah)."),
    }
}
