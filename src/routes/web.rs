use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    accounts, auth, backups, bandwidth, cron, cups, dashboard, domains, fail2ban, files, filesystems, firewall,
    firewalld, grub, hardware, logrotate, logs, lvm, mysql, network, nis, packages, partition, perl, php_config,
    postgres, processes, quotas, raid, ruby, server_status, servers, services as service_handlers, settings, setup,
    ssh, system_time, tcp_wrappers, terminal, virtual_server_terminal, virtual_servers,
};
use crate::http::middleware::require_panel_session;

pub fn routes(route: &mut Router) {
    route.get("/login", auth::show);
    route
        .post("/login", auth::login)
        .middleware(Throttle::per_minute(5).bucket("login"));
    route.get("/login/two-factor", auth::show_two_factor);
    route
        .post("/login/two-factor", auth::verify_two_factor)
        .middleware(Throttle::per_minute(10).bucket("two-factor"));
    route.post("/logout", auth::logout);

    route.get("/setup", setup::show);
    route.post("/setup/admin", setup::create_admin);

    route.middleware(require_panel_session).group(|route| {
        route.get("/", dashboard::show);
        route.post("/setup/hardening", setup::hardening_start);
        route.get("/setup/log", setup::hardening_log);
        route.get("/metrics", dashboard::metrics);
        route.get("/packages", packages::show);
        route.post("/packages/repositories/toggle", packages::toggle_repository);
        route.post("/packages/repositories/remove", packages::remove_repository);
        route.post("/packages/repositories/add", packages::add_repository);
        route.post("/packages/schedule", packages::update_schedule);
        route.post("/packages/update", packages::update_packages);
        route.get("/packages/upgrade-log", packages::upgrade_log);
        route.post("/services/{service}/control", service_handlers::control);
        route.get("/users", accounts::show);
        route.post("/users/create", accounts::create_user);
        route.post("/users/delete", accounts::delete_user);
        route
            .post("/users/password", accounts::set_password)
            .middleware(Throttle::per_minute(5).bucket("set-password"));
        route.post("/groups/create", accounts::create_group);
        route.post("/groups/delete", accounts::delete_group);
        route.get("/account/password", accounts::show_change_password);
        route
            .post("/account/password", accounts::change_own_password)
            .middleware(Throttle::per_minute(5).bucket("change-password"));
        route.get("/logs", logs::show);
        route.get("/logs/stream", logs::stream);
        route.get("/cron", cron::show);
        route.post("/cron/install", cron::install);
        route.post("/cron/remove", cron::remove);
        route.post("/cron/access/add", cron::access_add);
        route.post("/cron/access/remove", cron::access_remove);
        route.get("/processes", processes::show);
        route.post("/processes/kill", processes::kill);
        route.get("/logrotate", logrotate::show);
        route.post("/logrotate/save", logrotate::save);
        route.post("/logrotate/rotate", logrotate::rotate);
        route.post("/logrotate/delete", logrotate::remove);
        route.get("/backups", backups::show);
        route.post("/backups/create", backups::create);
        route.post("/backups/create-live", backups::create_live);
        route.get("/backups/create-log", backups::create_log);
        route.post("/backups/delete", backups::delete);
        route.get("/backups/browse", backups::browse);
        route.get("/backups/download/{name}", backups::download);
        route.get("/quotas", quotas::show);
        route.post("/quotas/set", quotas::set);
        route.get("/filesystems", filesystems::show);
        route.post("/filesystems/mount", filesystems::mount);
        route.post("/filesystems/unmount", filesystems::unmount);
        route.get("/services", service_handlers::show);
        route.get("/domains", domains::show);
        route.get("/settings", settings::show);
        route.post("/settings/ip/add", settings::ip_add);
        route.post("/settings/ip/remove", settings::ip_remove);
        route.post("/settings/password-policy", settings::password_policy);
        route.post("/settings/two-factor", settings::two_factor);
        route.post("/settings/sessions/delete", settings::delete_session);
        route.post("/settings/totp/start", settings::totp_start);
        route.post("/settings/totp/confirm", settings::totp_confirm);
        route.post("/settings/totp/disable", settings::totp_disable);
        route.post("/settings/env", settings::env_set);
        route.post("/settings/port", settings::panel_port);
        route.post("/settings/tls", settings::tls);
        route.post("/settings/vhost", settings::vhost);
        route.get("/servers", servers::index);
        route.get("/servers/{module}", servers::show);
        route.post("/servers/config", servers::save_config);
        route.post("/servers/{module}/test-config", servers::test_config);
        route.post("/servers/{module}/setup", servers::setup);
        route.get("/servers/{module}/setup-log", servers::setup_log);
        route.post("/servers/{module}/create-vhost", servers::create_vhost);
        route.post("/webserver-convert/preview", servers::convert_preview);
        route.post("/webserver-convert/apply", servers::convert_apply);
        route.get("/awstats", servers::awstats_show);
        route.post("/awstats/generate", servers::awstats_generate);
        route.post("/awstats/generate-live", servers::awstats_generate_live);
        route.get("/awstats/generate-log", servers::awstats_generate_log);
        route.get("/mysql", mysql::show);
        route.get("/mysql/databases", mysql::show);
        route.get("/mysql/tables", mysql::show_tables);
        route.get("/mysql/data", mysql::show_data);
        route.get("/mysql/users", mysql::show_users);
        route.get("/mysql/grants", mysql::show_grants);
        route.get("/mysql/binlog", mysql::show_binlog);
        route.get("/mysql/connection", mysql::show_connection);
        route.get("/mysql/ssl", mysql::show_ssl);
        route.get("/mysql/admin-password", mysql::show_admin_password);
        route.post("/mysql/databases/create", mysql::create_database);
        route.post("/mysql/databases/drop", mysql::drop_database);
        route.post("/mysql/databases/alter", mysql::alter_database);
        route.post("/mysql/users/create", mysql::create_user);
        route.post("/mysql/users/drop", mysql::drop_user);
        route.post("/mysql/grants", mysql::grant_change);
        route.post("/mysql/tables/update-cell", mysql::update_cell);
        route.post("/mysql/tables/delete-row", mysql::delete_row);
        route.post("/mysql/admin-password", mysql::admin_password);
        route.post("/mysql/test-connection", mysql::test_connection);
        route.post("/mysql/databases/backup", mysql::backup_start);
        route.get("/mysql/databases/backup-log", mysql::backup_log);
        route.get("/mysql/databases/download", mysql::backup_download);
        route.post("/mysql/databases/delete-backup", mysql::backup_delete);
        route.get("/postgres", postgres::show);
        route.get("/postgres/databases", postgres::show);
        route.get("/postgres/tables", postgres::show_tables);
        route.get("/postgres/data", postgres::show_data);
        route.get("/postgres/users", postgres::show_users);
        route.get("/postgres/grants", postgres::show_grants);
        route.get("/postgres/wal", postgres::show_wal);
        route.get("/postgres/connection", postgres::show_connection);
        route.get("/postgres/ssl", postgres::show_ssl);
        route.get("/postgres/admin-password", postgres::show_admin_password);
        route.get("/postgres/pg-hba", postgres::show_hba);
        route.post("/postgres/pg-hba/add", postgres::hba_add);
        route.post("/postgres/pg-hba/delete", postgres::hba_delete);
        route.post("/postgres/databases/create", postgres::create_database);
        route.post("/postgres/databases/rename", postgres::rename_database);
        route.post("/postgres/databases/drop", postgres::drop_database);
        route.post("/postgres/users/create", postgres::create_user);
        route.post("/postgres/users/drop", postgres::drop_user);
        route.post("/postgres/grants", postgres::grant_change);
        route.post("/postgres/tables/update-cell", postgres::update_cell);
        route.post("/postgres/tables/delete-row", postgres::delete_row);
        route.post("/postgres/admin-password", postgres::admin_password);
        route.post("/postgres/test-connection", postgres::test_connection);
        route.post("/postgres/databases/backup", postgres::backup_start);
        route.get("/postgres/databases/backup-log", postgres::backup_log);
        route.get("/postgres/databases/download", postgres::backup_download);
        route.post("/postgres/databases/delete-backup", postgres::backup_delete);
        route.get("/ssh", ssh::show);
        route.post("/ssh/setting", ssh::set_setting);
        route.post("/ssh/keys/add", ssh::add_key);
        route.post("/ssh/keys/delete", ssh::delete_key);
        route.post("/ssh/keys/generate", ssh::generate_key);
        route.post("/ssh/host-keys/generate", ssh::host_key_generate);
        route.post("/ssh/host-keys/delete", ssh::host_key_delete);
        route.post("/ssh/host-keys/rotate", ssh::host_key_rotate);
        route.get("/files", files::show);
        route.get("/transfer", files::transfer_show);
        route.get("/files/list", files::list_json);
        route.get("/files/read", files::read_json);
        route.get("/files/download", files::download);
        route.post("/files/write", files::write);
        route.post("/files/mkdir", files::mkdir);
        route.post("/files/create", files::create);
        route.post("/files/delete", files::delete);
        route.post("/files/rename", files::rename);
        route.post("/files/copy", files::copy);
        route.post("/files/chmod", files::chmod);
        route.post("/files/chown", files::chown);
        route.post("/files/download-web", files::download_web);
        route
            .post("/files/upload", files::upload)
            .middleware(LimitUploads::megabytes(100));
        route.get("/perl", perl::show);
        route.post("/perl/install", perl::install);
        route.post("/perl/uninstall", perl::uninstall);
        route.get("/perl/op-log", perl::op_log);
        route.get("/ruby", ruby::show);
        route.post("/ruby/install", ruby::install);
        route.post("/ruby/uninstall", ruby::uninstall);
        route.get("/ruby/op-log", ruby::op_log);
        route.get("/php", php_config::show);
        route.post("/php/setting", php_config::set_value);
        route.post("/php/raw-save", php_config::save_raw);
        route.get("/status", server_status::show);
        route.get("/status/metrics", server_status::metrics_json);
        route.get("/terminal", terminal::show);
        route
            .post("/terminal/run", terminal::run)
            .middleware(Throttle::per_minute(120).bucket("terminal"));
        route
            .post("/terminal/complete", terminal::complete)
            .middleware(Throttle::per_minute(300).bucket("terminal-complete"));
        route.get("/bandwidth", bandwidth::show);
        route.get("/bandwidth/metrics", bandwidth::metrics_json);
        route.get("/fail2ban", fail2ban::show);
        route.post("/fail2ban/ban", fail2ban::ban);
        route.post("/fail2ban/unban", fail2ban::unban);
        route.post("/fail2ban/setting", fail2ban::set_setting);
        route.post("/fail2ban/save-local", fail2ban::save_local);
        route.post("/fail2ban/reload", fail2ban::reload);
        route.get("/firewalld", firewalld::show);
        route.post("/firewalld/add-service", firewalld::add_service);
        route.post("/firewalld/remove-service", firewalld::remove_service);
        route.post("/firewalld/add-port", firewalld::add_port);
        route.post("/firewalld/remove-port", firewalld::remove_port);
        route.post("/firewalld/add-source", firewalld::add_source);
        route.post("/firewalld/remove-source", firewalld::remove_source);
        route.post("/firewalld/default-zone", firewalld::set_default_zone);
        route.post("/firewalld/reload", firewalld::reload);
        route.get("/firewall", firewall::show);
        route.post("/firewall/add", firewall::add_rule);
        route.post("/firewall/delete", firewall::delete_rule);
        route.get("/network", network::show);
        route.post("/network/iface-up", network::iface_up);
        route.post("/network/iface-down", network::iface_down);
        route.post("/network/route-add", network::route_add);
        route.post("/network/route-del", network::route_del);
        route.post("/network/hostname", network::set_hostname);
        route.post("/network/dns", network::apply_dns);
        route.post("/network/dns-raw", network::save_dns_raw);
        route.post("/network/hosts", network::save_hosts);
        route.get("/nis", nis::show);
        route.get("/nis/table-read", nis::table_read);
        route.post("/nis/client-apply", nis::client_apply);
        route.post("/nis/server-apply", nis::server_apply);
        route.post("/nis/service", nis::service_control);
        route.post("/nis/table-save", nis::table_save);
        route.post("/nis/securenets", nis::securenets_save);
        route.post("/nis/make-maps", nis::make_maps);
        route.post("/nis/setup", nis::setup);
        route.get("/nis/op-log", nis::op_log);
        route.get("/wrappers", tcp_wrappers::show);
        route.post("/wrappers/add", tcp_wrappers::add_rule);
        route.post("/wrappers/delete", tcp_wrappers::delete_rule);
        route.post("/wrappers/save", tcp_wrappers::save_file);
        route.get("/grub", grub::show);
        route.post("/grub/setting", grub::set_value);
        route.post("/grub/raw-save", grub::save_raw);
        route.post("/grub/regenerate", grub::regenerate);
        route.get("/hardware", hardware::show);
        route.get("/raid", raid::show);
        route.post("/raid/create", raid::create);
        route.post("/raid/stop", raid::stop);
        route.post("/raid/assemble", raid::assemble);
        route.post("/raid/save-config", raid::save_config);
        route.get("/lvm", lvm::show);
        route.post("/lvm/pvcreate", lvm::pvcreate);
        route.post("/lvm/vgcreate", lvm::vgcreate);
        route.post("/lvm/lvcreate", lvm::lvcreate);
        route.post("/lvm/lvremove", lvm::lvremove);
        route.post("/lvm/lvextend", lvm::lvextend);
        route.post("/lvm/vgremove", lvm::vgremove);
        route.get("/partitions", partition::show);
        route.post("/partitions/table", partition::create_table);
        route.post("/partitions/create", partition::create_partition);
        route.post("/partitions/delete", partition::delete_partition);
        route.post("/partitions/format", partition::format_partition);
        route.get("/printers", cups::show);
        route.post("/printers/add", cups::add);
        route.post("/printers/action", cups::printer_action);
        route.post("/printers/cancel", cups::cancel);
        route.post("/printers/service", cups::service_control);
        route.post("/printers/setup", cups::setup);
        route.get("/printers/setup-log", cups::setup_log);
        route.get("/time", system_time::show);
        route.post("/time/set-datetime", system_time::set_datetime);
        route.post("/time/set-timezone", system_time::set_timezone);
        route.post("/time/set-ntp", system_time::set_ntp);
        route.post("/time/sync", system_time::sync_now);
        route.post("/time/servers", system_time::apply_servers);
        route.get("/virtualservers", virtual_servers::show);
        route.post("/virtualservers/create-live", virtual_servers::create_live);
        route.post("/virtualservers/migrate-live", virtual_servers::migrate_live);
        route.post("/virtualservers/clone-live", virtual_servers::clone_live);
        route.post("/virtualservers/action", virtual_servers::action);
        route.post("/virtualservers/delete-live", virtual_servers::delete_live);
        route.post("/virtualservers/cert", virtual_servers::install_cert);
        route.post("/virtualservers/cert-paths", virtual_servers::install_cert_paths);
        route
            .post("/virtualservers/cert-upload", virtual_servers::install_cert_upload)
            .middleware(LimitUploads::megabytes(2));
        route.post("/virtualservers/remove-cert", virtual_servers::remove_cert);
        route.post("/virtualservers/generate-cert", virtual_servers::generate_cert);
        route.post("/virtualservers/letsencrypt-live", virtual_servers::letsencrypt_live);
        route.post("/virtualservers/dns-add", virtual_servers::dns_add);
        route.post("/virtualservers/dns-remove", virtual_servers::dns_remove);
        route.post("/virtualservers/dns-option", virtual_servers::dns_option);
        route.post("/virtualservers/web-proxy", virtual_servers::web_proxy);
        route.post("/virtualservers/php-version", virtual_servers::php_version);
        route.post("/virtualservers/php-mode", virtual_servers::php_mode);
        route.post("/virtualservers/php-log", virtual_servers::php_log);
        route.post("/virtualservers/php-ini", virtual_servers::php_ini_set);
        route.post("/virtualservers/redirect", virtual_servers::redirect_create);
        route.post("/virtualservers/redirect-delete", virtual_servers::redirect_delete);
        route.post("/virtualservers/proxy", virtual_servers::proxy_create);
        route.post("/virtualservers/proxy-delete", virtual_servers::proxy_delete);
        route.post("/virtualservers/script-live", virtual_servers::script_live);
        route.post("/virtualservers/disk-calc", virtual_servers::disk_calc);
        route.get("/virtualservers/disk-usage", virtual_servers::disk_usage_json);
        route.get("/virtualservers/terminal-data", virtual_server_terminal::data);
        route
            .post("/virtualservers/terminal/run", virtual_server_terminal::run)
            .middleware(Throttle::per_minute(120).bucket("terminal"));
        route
            .post("/virtualservers/terminal/complete", virtual_server_terminal::complete)
            .middleware(Throttle::per_minute(300).bucket("terminal-complete"));
        route.get("/virtualservers/ssl-data", virtual_servers::ssl_data);
        route.get("/virtualservers/dns-data", virtual_servers::dns_data);
        route.get("/virtualservers/apps-data", virtual_servers::apps_data);
        route.get("/virtualservers/web-data", virtual_servers::web_data);
        route.get("/virtualservers/logs", virtual_servers::logs_json);
        route.get("/virtualservers/op-log", virtual_servers::op_log);
        route.get("/awstats/report/{domain}", servers::awstats_report_file);
    });

    route.fallback(async || laravel::abort(404));
}
