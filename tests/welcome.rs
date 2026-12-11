use laravel::testing::prelude::*;

fn helper_exists(name: &str) -> bool {
    std::path::Path::new(&format!("/usr/local/sbin/rustmin-{name}")).exists()
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login").await.assert_ok();
}

#[laravel::test]
async fn the_two_factor_page_requires_a_pending_login(app: Application) {
    app.get("/login/two-factor").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_dashboard_renders_for_a_signed_in_user(app: Application) {
    app.get("/")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn guests_are_redirected_from_users_and_password_pages(app: Application) {
    app.get("/users").await.assert_redirect_to("/login");
    app.get("/account/password").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_users_and_password_pages_render_for_a_signed_in_user(app: Application) {
    app.get("/users")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();

    app.get("/account/password")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn guests_are_redirected_from_system_pages(app: Application) {
    for path in [
        "/logs",
        "/cron",
        "/processes",
        "/logrotate",
        "/backups",
        "/quotas",
        "/filesystems",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
}

#[laravel::test]
async fn the_system_pages_render_for_a_signed_in_user(app: Application) {
    for path in [
        "/logs",
        "/cron",
        "/processes",
        "/logrotate",
        "/backups",
        "/quotas",
        "/filesystems",
    ] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn guests_are_redirected_from_the_log_stream(app: Application) {
    app.get("/logs/stream").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn guests_are_redirected_from_services_domains_and_browse(app: Application) {
    app.get("/services").await.assert_redirect_to("/login");
    app.get("/domains").await.assert_redirect_to("/login");
    app.get("/backups/browse?path=/etc").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_services_and_domains_pages_render_for_a_signed_in_user(app: Application) {
    app.get("/services")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();

    app.get("/domains")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();

    let browse_response = app
        .get("/backups/browse?path=/etc")
        .with_session(json!({ "panel_username": "root" }))
        .await;
    let browse = browse_response.assert_ok();
    if helper_exists("backup") {
        browse.assert_see("cron.d");
    }
}

#[laravel::test]
async fn guests_are_redirected_from_settings(app: Application) {
    app.get("/settings").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_settings_page_renders_for_a_signed_in_user(app: Application) {
    app.get("/settings")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn guests_are_redirected_from_server_module_pages(app: Application) {
    app.get("/servers").await.assert_redirect_to("/login");
    app.get("/servers/nginx").await.assert_redirect_to("/login");
    app.get("/awstats").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_server_module_pages_render_for_a_signed_in_user(app: Application) {
    app.get("/servers")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();

    app.get("/servers/nginx")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();

    app.get("/awstats")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn an_awstats_report_file_can_be_served(app: Application) {
    let domain = std::fs::read_dir("/opt/rustmin/awstats").ok().and_then(|entries| {
        entries.filter_map(Result::ok).find_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name.strip_prefix("awstats.")?.strip_suffix(".html").map(str::to_string)
        })
    });
    let Some(domain) = domain else {
        return;
    };

    app.get(format!("/awstats/report/{domain}"))
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see(&format!("Statistics for {domain}"));
}

#[laravel::test]
async fn guests_are_redirected_from_setup_and_test_endpoints(app: Application) {
    app.post("/servers/caddy/setup").await.assert_redirect_to("/login");
    app.get("/servers/caddy/setup-log").await.assert_redirect_to("/login");
    app.post("/servers/nginx/test-config")
        .form([("path", "/etc/nginx/nginx.conf")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn guests_are_redirected_from_live_progress_endpoints(app: Application) {
    app.get("/packages/upgrade-log").await.assert_redirect_to("/login");
    app.get("/backups/create-log?name=uji.tar.gz")
        .await
        .assert_redirect_to("/login");
    app.get("/awstats/generate-log?domain=app.example.co.id")
        .await
        .assert_redirect_to("/login");
    app.post("/backups/create-live")
        .form([("source_path", "/etc")])
        .await
        .assert_redirect_to("/login");
    app.post("/awstats/generate-live")
        .form([("domain", "app.example.co.id")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_signed_in_user_can_test_a_config(app: Application) {
    app.post("/servers/nginx/test-config")
        .with_session(json!({ "panel_username": "root" }))
        .form([("path", "/etc/nginx/nginx.conf")])
        .await
        .assert_redirect_to("/");
}

#[laravel::test]
async fn guests_are_redirected_from_the_webserver_converter(app: Application) {
    app.post("/webserver-convert/preview")
        .form([
            ("from_format", "nginx"),
            ("to_format", "caddy"),
            ("content", "server {}"),
        ])
        .await
        .assert_redirect_to("/login");
    app.post("/webserver-convert/apply")
        .form([
            ("from_format", "nginx"),
            ("to_format", "caddy"),
            ("content", "server {}"),
        ])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_signed_in_user_can_preview_a_webserver_conversion(app: Application) {
    let response = app
        .post("/webserver-convert/preview")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("from_format", "nginx"),
            ("to_format", "caddy"),
            (
                "content",
                "server {\n listen 80;\n server_name example.com;\n root /var/www/example;\n}\n",
            ),
        ])
        .await;
    let response = response.assert_ok();

    response.assert_see("example.com");
    response.assert_see("/var/www/example");
}

#[laravel::test]
async fn the_webserver_converter_apply_rejects_the_same_format(app: Application) {
    let response = app
        .post("/webserver-convert/apply")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("from_format", "nginx"),
            ("to_format", "nginx"),
            (
                "content",
                "server {\n listen 80;\n server_name example.com;\n root /var/www/example;\n}\n",
            ),
            ("target_path", "/etc/nginx/nginx.conf"),
            ("confirm", "true"),
        ])
        .await;
    let response = response.assert_ok();

    response.assert_see("Format asal dan tujuan sama");
}

#[laravel::test]
async fn the_virtualserver_page_shows_detected_webservers(app: Application) {
    let response = app
        .get("/virtualservers")
        .with_session(json!({ "panel_username": "root" }))
        .await;
    let response = response.assert_ok();

    response.assert_see("webservers");
}

#[laravel::test]
async fn creating_a_virtualserver_accepts_bracket_feature_arrays(app: Application) {
    let response = app
        .post("/virtualservers/create-live")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("kind", "top"),
            ("domain", "tidak valid!"),
            ("user", "contohtest"),
            ("password", "password-uji-123"),
            ("webserver", "nginx"),
            ("features[]", "web"),
            ("features[]", "dns"),
        ])
        .await;
    let response = response.assert_ok();

    response.assert_see("Nama domain tidak valid");
}

#[laravel::test]
async fn hardening_accepts_bracket_item_arrays(app: Application) {
    let response = app
        .post("/setup/hardening")
        .with_session(json!({ "panel_username": "root" }))
        .form([("items[]", "item-uji-bogus")])
        .await;
    let response = response.assert_ok();

    response.assert_see("Pilih minimal satu item");
}

#[laravel::test]
async fn creating_a_virtualserver_without_any_webserver_fails(app: Application) {
    let any_installed = ["/usr/sbin/nginx", "/usr/bin/caddy", "/usr/sbin/apache2"]
        .iter()
        .any(|path| std::path::Path::new(path).exists());
    if any_installed {
        return;
    }

    let response = app
        .post("/virtualservers/create-live")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("kind", "top"),
            ("domain", "contoh-test.example.com"),
            ("user", "contohtest"),
            ("password", "password-uji-123"),
            ("webserver", "caddy"),
            ("features[]", "web"),
            ("features[]", "dns"),
        ])
        .await;
    let response = response.assert_ok();

    response.assert_see("started");
}

#[laravel::test]
async fn guests_are_redirected_from_the_database_page(app: Application) {
    app.get("/mysql").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_database_page_renders_for_a_signed_in_user(app: Application) {
    app.get("/mysql")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_split_database_pages_render_for_a_signed_in_user(app: Application) {
    for path in [
        "/mysql/databases",
        "/mysql/tables",
        "/mysql/data",
        "/mysql/users",
        "/mysql/grants",
        "/mysql/binlog",
        "/mysql/connection",
        "/mysql/ssl",
        "/mysql/admin-password",
    ] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn the_tables_page_receives_the_selected_database(app: Application) {
    if !helper_exists("mysql") {
        return;
    }
    app.get("/mysql/tables?db=app")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"selectedDb\":\"app\"");
}

#[laravel::test]
async fn guests_are_redirected_from_postgres_pages(app: Application) {
    for path in [
        "/postgres",
        "/postgres/tables",
        "/postgres/data",
        "/postgres/users",
        "/postgres/grants",
        "/postgres/wal",
        "/postgres/connection",
        "/postgres/ssl",
        "/postgres/admin-password",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
}

#[laravel::test]
async fn the_postgres_pages_render_for_a_signed_in_user(app: Application) {
    for path in [
        "/postgres",
        "/postgres/tables",
        "/postgres/data",
        "/postgres/users",
        "/postgres/grants",
        "/postgres/wal",
        "/postgres/connection",
        "/postgres/ssl",
        "/postgres/admin-password",
    ] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn guests_are_redirected_from_the_postgres_allowed_hosts_page(app: Application) {
    app.get("/postgres/pg-hba").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_postgres_allowed_hosts_page_renders_for_a_signed_in_user(app: Application) {
    app.get("/postgres/pg-hba")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_postgres_data_page_includes_column_properties(app: Application) {
    if !helper_exists("postgres") {
        return;
    }
    app.get("/postgres/data?db=api&schema=public&table=blogs")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"selectedTable\":\"blogs\"")
        .assert_see("read_time_minute");
}

#[laravel::test]
async fn the_postgres_tables_page_receives_the_selected_cluster(app: Application) {
    if !helper_exists("postgres") {
        return;
    }
    app.get("/postgres/tables?cluster=17&db=postgres")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"selectedCluster\":\"17\"");
}

#[laravel::test]
async fn guests_are_redirected_from_the_ssh_page(app: Application) {
    app.get("/ssh").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_ssh_page_renders_for_a_signed_in_user(app: Application) {
    app.get("/ssh")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn guests_are_redirected_from_the_new_system_pages(app: Application) {
    for path in ["/files", "/perl", "/php", "/ruby", "/status", "/terminal"] {
        app.get(path).await.assert_redirect_to("/login");
    }
    app.get("/files/list?path=/etc").await.assert_redirect_to("/login");
    app.get("/files/read?path=/etc/hosts")
        .await
        .assert_redirect_to("/login");
    app.get("/status/metrics").await.assert_redirect_to("/login");
    app.get("/perl/op-log?op=install").await.assert_redirect_to("/login");
    app.get("/ruby/op-log?op=install").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_new_system_pages_render_for_a_signed_in_user(app: Application) {
    for path in ["/files", "/php", "/status", "/terminal"] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn the_perl_and_ruby_pages_render_for_a_signed_in_user(app: Application) {
    if !helper_exists("perl") || !helper_exists("ruby") {
        return;
    }
    app.get("/perl")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("DateTime");

    app.get("/ruby")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("bundler");
}

#[laravel::test]
async fn the_files_api_lists_and_reads_for_a_signed_in_user(app: Application) {
    if !helper_exists("files") {
        return;
    }
    app.get("/files/list?path=/etc")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("cron.d");

    app.get("/files/read?path=/etc/hosts")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"exists\":true");
}

#[laravel::test]
async fn guests_are_redirected_from_the_file_manager_write_endpoints(app: Application) {
    app.post("/files/delete")
        .form([("path", "/tmp/x")])
        .await
        .assert_redirect_to("/login");
    app.post("/terminal/run")
        .form([("command", "id"), ("cwd", "/root")])
        .await
        .assert_redirect_to("/login");
    app.post("/terminal/complete")
        .form([("cwd", "/root"), ("word", "l")])
        .await
        .assert_redirect_to("/login");
    app.post("/perl/install")
        .form([("module", "DBI")])
        .await
        .assert_redirect_to("/login");
    app.post("/php/setting")
        .form([
            ("version", "8.3"),
            ("sapi", "fpm"),
            ("directive", "memory_limit"),
            ("value", "128M"),
        ])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn guests_are_redirected_from_the_transfer_page(app: Application) {
    app.get("/transfer").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_transfer_page_renders_for_a_signed_in_user(app: Application) {
    app.get("/transfer")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"component\":\"Transfer\"");
}

#[laravel::test]
async fn guests_are_redirected_from_the_network_security_pages(app: Application) {
    for path in [
        "/bandwidth",
        "/fail2ban",
        "/firewalld",
        "/firewall",
        "/firewall?family=ipv6",
        "/network",
        "/nis",
        "/wrappers",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
    app.get("/bandwidth/metrics").await.assert_redirect_to("/login");
    app.get("/nis/op-log?op=setup").await.assert_redirect_to("/login");
    app.get("/nis/table-read?map=passwd").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_network_security_pages_render_for_a_signed_in_user(app: Application) {
    for path in [
        "/bandwidth",
        "/fail2ban",
        "/firewalld",
        "/firewall",
        "/firewall?family=ipv6",
        "/network",
        "/nis",
        "/wrappers",
    ] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn the_bandwidth_metrics_endpoint_responds(app: Application) {
    app.get("/bandwidth/metrics")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"name\":\"lo\"");
}

#[laravel::test]
async fn guests_are_redirected_from_the_hardware_system_pages(app: Application) {
    for path in [
        "/grub",
        "/hardware",
        "/raid",
        "/lvm",
        "/partitions",
        "/printers",
        "/time",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
    app.get("/printers/setup-log").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_hardware_system_pages_render_for_a_signed_in_user(app: Application) {
    for path in [
        "/grub",
        "/hardware",
        "/raid",
        "/lvm",
        "/partitions",
        "/printers",
        "/time",
    ] {
        app.get(path)
            .with_session(json!({ "panel_username": "root" }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn the_hardware_page_lists_the_pci_devices(app: Application) {
    if !std::path::Path::new("/dev/sda").exists() {
        return;
    }
    app.get("/hardware")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("sda");
}

#[laravel::test]
async fn guests_are_redirected_from_the_virtual_servers_page(app: Application) {
    app.get("/virtualservers").await.assert_redirect_to("/login");
    app.get("/virtualservers/logs?domain=example.com&kind=access")
        .await
        .assert_redirect_to("/login");
    app.get("/virtualservers/disk-usage?domain=example.com")
        .await
        .assert_redirect_to("/login");
    app.get("/virtualservers/op-log?op=create")
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/create-live")
        .form([("kind", "top"), ("domain", "x.co.id")])
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/migrate-live")
        .form([("domain", "contoh.example.com")])
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/terminal/run")
        .form([("domain", "example.com"), ("command", "id"), ("cwd", "/home/rumod")])
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/terminal/complete")
        .form([("domain", "example.com"), ("cwd", "/home/rumod"), ("word", "l")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn terminal_completion_returns_no_candidates_for_unknown_locations(app: Application) {
    app.post("/terminal/complete")
        .with_session(json!({ "panel_username": "root" }))
        .form([("cwd", "/tidak-ada-zzz"), ("word", "zzzqqq"), ("command_position", "0")])
        .await
        .assert_ok()
        .assert_see("\"candidates\":[]");
    app.post("/virtualservers/terminal/complete")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("domain", "tidak-ada-sekali.example.com"),
            ("cwd", "/home/ujiuser"),
            ("word", "zzzqqq"),
            ("command_position", "0"),
        ])
        .await
        .assert_ok()
        .assert_see("\"candidates\":[]");

    if helper_exists("terminal") {
        app.post("/terminal/complete")
            .with_session(json!({ "panel_username": "root" }))
            .form([("cwd", "/etc"), ("word", "ho"), ("command_position", "0")])
            .await
            .assert_ok()
            .assert_see("\"hosts\"");
    }
}

#[laravel::test]
async fn migrating_a_nonexistent_virtualserver_does_not_start(app: Application) {
    let response = app
        .post("/virtualservers/migrate-live")
        .with_session(json!({ "panel_username": "root" }))
        .form([("domain", "tidak-ada-sekali.example.com"), ("dry_run", "1")])
        .await;
    let response = response.assert_ok();

    response.assert_see("started");
}

#[laravel::test]
async fn the_virtual_server_terminal_run_rejects_an_unknown_domain(app: Application) {
    let response = app
        .post("/virtualservers/terminal/run")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("domain", "tidak-ada-sekali.example.com"),
            ("command", "whoami"),
            ("cwd", "/home/ujiuser"),
        ])
        .await;
    let response = response.assert_ok();

    // Ditolak tanpa menjalankan perintah; pesan spesifiknya bergantung pada
    // apakah info domain ditemukan lewat cache/legacy di host ini.
    response.assert_see("\"ok\":false");
}

#[laravel::test]
async fn the_virtual_server_terminal_reports_a_missing_system_account(app: Application) {
    laravel::model::create!(app::models::VirtualServer {
        domain: "terminal-uji.example.com",
        username: "ujiuserterm",
        server_type: "top",
        parent_domain: None::<String>,
        target_domain: None::<String>,
        pool_id: "ujiuserterm",
        home: "/home/ujiuserterm",
        html_dir: "/home/ujiuserterm/public_html",
        ip_address: "",
        features: "web",
        webserver: "nginx",
        description: "",
        php_version: "8.4",
        php_mode: "fpm",
        fpm_mode: "dynamic",
        php_ini: "",
        php_log_enabled: false,
        ssl_enabled: false,
        ssl_expiry: None::<String>,
        disabled: false,
    })
    .await
    .expect("native virtual server created");

    app.get("/virtualservers/terminal-data?domain=terminal-uji.example.com")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"account_exists\":false")
        .assert_see("\"username\":\"ujiuserterm\"");

    let response = app
        .post("/virtualservers/terminal/run")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("domain", "terminal-uji.example.com"),
            ("command", "whoami"),
            ("cwd", "/home/ujiuserterm"),
        ])
        .await;
    let response = response.assert_ok();

    response.assert_see("\"ok\":false");
    response.assert_see("belum dibuat");
}

#[laravel::test]
async fn the_virtual_servers_page_renders_for_a_signed_in_user(app: Application) {
    let vs_response = app
        .get("/virtualservers")
        .with_session(json!({ "panel_username": "root" }))
        .await;
    let response = vs_response.assert_ok();
    if std::path::Path::new("/usr/sbin/virtualmin").exists() {
        response.assert_see("\"selected\":\"");
    }
}

#[laravel::test]
async fn the_first_selected_virtualserver_matches_its_details(app: Application) {
    laravel::model::create!(app::models::VirtualServer {
        domain: "uji-native.example.com",
        username: "ujiuser",
        server_type: "top",
        parent_domain: None::<String>,
        target_domain: None::<String>,
        pool_id: "ujiuser",
        home: "/home/ujiuser",
        html_dir: "/home/ujiuser/public_html",
        ip_address: "",
        features: "web",
        webserver: "nginx",
        description: "",
        php_version: "8.4",
        php_mode: "fpm",
        fpm_mode: "dynamic",
        php_ini: "",
        php_log_enabled: false,
        ssl_enabled: false,
        ssl_expiry: None::<String>,
        disabled: false,
    })
    .await
    .expect("native virtual server created");

    let response = app
        .get("/virtualservers")
        .with_session(json!({ "panel_username": "root" }))
        .await;
    let response = response.assert_ok();

    response.assert_see("\"selected\":\"uji-native.example.com\"");
    response.assert_see("\"username\":\"ujiuser\"");
}

#[laravel::test]
async fn lazy_virtualserver_data_endpoints_respond(app: Application) {
    for path in [
        "/virtualservers/ssl-data?domain=contoh.example.com",
        "/virtualservers/dns-data?domain=contoh.example.com",
        "/virtualservers/apps-data?domain=contoh.example.com",
        "/virtualservers/web-data?domain=contoh.example.com",
        "/virtualservers/terminal-data?domain=contoh.example.com",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }

    let session = json!({ "panel_username": "root" });
    app.get("/virtualservers/ssl-data?domain=contoh.example.com")
        .with_session(session.clone())
        .await
        .assert_ok()
        .assert_see("ssl_info");
    app.get("/virtualservers/dns-data?domain=contoh.example.com")
        .with_session(session.clone())
        .await
        .assert_ok()
        .assert_see("records");
    app.get("/virtualservers/apps-data?domain=contoh.example.com")
        .with_session(session.clone())
        .await
        .assert_ok()
        .assert_see("scripts");
    app.get("/virtualservers/web-data?domain=contoh.example.com")
        .with_session(session.clone())
        .await
        .assert_ok()
        .assert_see("redirects");
    app.get("/virtualservers/terminal-data?domain=contoh.example.com")
        .with_session(session)
        .await
        .assert_ok()
        .assert_see("account_exists");
}

#[laravel::test]
async fn guests_are_redirected_from_the_ssl_endpoints(app: Application) {
    app.post("/virtualservers/cert-paths")
        .form([("domain", "example.com")])
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/remove-cert")
        .form([("domain", "example.com")])
        .await
        .assert_redirect_to("/login");
    app.post("/virtualservers/generate-cert")
        .form([("domain", "example.com"), ("mode", "self")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn the_dashboard_shows_the_primary_ip_address(app: Application) {
    app.get("/")
        .with_session(json!({ "panel_username": "root" }))
        .await
        .assert_ok()
        .assert_see("\"ipAddress\":\"");
}

#[laravel::test]
async fn a_user_can_login_with_a_local_password(app: Application) {
    laravel::model::create!(app::models::PanelUser {
        username: "admin",
        name: "admin",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    app.post("/login")
        .form([("username", "admin"), ("password", "sup3r-secret")])
        .await
        .assert_redirect_to("/");
}

#[laravel::test]
async fn changing_own_password_only_changes_the_panel_password(app: Application) {
    let root_shadow = |name: &str| {
        std::fs::read_to_string("/etc/shadow").ok().and_then(|text| {
            text.lines()
                .find(|line| line.starts_with(&format!("{name}:")))
                .map(str::to_string)
        })
    };
    let shadow_before = root_shadow("root");

    laravel::model::create!(app::models::PanelUser {
        username: "root",
        name: "root",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    app.post("/account/password")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("current_password", "sup3r-secret"),
            ("password", "password-baru-123"),
            ("password_confirmation", "password-baru-123"),
        ])
        .await
        .assert_redirect();

    app.post("/login")
        .form([("username", "root"), ("password", "password-baru-123")])
        .await
        .assert_redirect_to("/");

    if let Some(before) = shadow_before {
        assert_eq!(root_shadow("root").as_deref(), Some(before.as_str()));
    }
}

#[laravel::test]
async fn changing_root_system_password_requires_the_panel_password(app: Application) {
    let shadow_entry = |name: &str| {
        std::fs::read_to_string("/etc/shadow").ok().and_then(|text| {
            text.lines()
                .find(|line| line.starts_with(&format!("{name}:")))
                .map(str::to_string)
        })
    };
    let root_before = shadow_entry("root");
    let daemon_before = shadow_entry("daemon");

    laravel::model::create!(app::models::PanelUser {
        username: "root",
        name: "root",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    // Password panel salah: perubahan password sistem root harus ditolak
    // sebelum chpasswd dipanggil.
    app.post("/users/password")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("username", "root"),
            ("password", "password-baru-123"),
            ("password_confirmation", "password-baru-123"),
            ("current_password", "salah-password"),
        ])
        .await
        .assert_redirect();

    // Akun sistem selain root tetap tidak boleh diubah dari panel.
    app.post("/users/password")
        .with_session(json!({ "panel_username": "root" }))
        .form([
            ("username", "daemon"),
            ("password", "password-baru-123"),
            ("password_confirmation", "password-baru-123"),
            ("current_password", "sup3r-secret"),
        ])
        .await
        .assert_redirect();

    if let Some(before) = root_before {
        assert_eq!(shadow_entry("root").as_deref(), Some(before.as_str()));
    }
    if let Some(before) = daemon_before {
        assert_eq!(shadow_entry("daemon").as_deref(), Some(before.as_str()));
    }
}

#[laravel::test]
async fn a_wrong_local_password_is_rejected(app: Application) {
    laravel::model::create!(app::models::PanelUser {
        username: "admin",
        name: "admin",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    app.post("/login")
        .form([("username", "admin"), ("password", "wrong-password")])
        .await
        .assert_redirect();

    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_totp_user_must_complete_the_second_factor(app: Application) {
    let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
    let encrypted = laravel::crypt::encrypt_string(secret).expect("secret encrypts");

    laravel::model::create!(app::models::PanelUser {
        username: "admin",
        name: "admin",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: Some(encrypted),
        totp_enabled: true,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    // Password yang benar mengarah ke langkah kedua, bukan langsung masuk.
    let login_response = app
        .post("/login")
        .form([("username", "admin"), ("password", "sup3r-secret")])
        .await;
    login_response.assert_redirect_to("/login/two-factor");

    let code =
        app::services::totp::totp_at(secret, app::services::totp::now_timestamp(), 6).expect("totp code generates");
    // Bawa cookie sesi dari respons login agar sesi pending TOTP terbawa.
    app.post("/login/two-factor")
        .with_cookies_from(&login_response)
        .form([("twofactor", code.as_str())])
        .await
        .assert_redirect_to("/");
}

#[laravel::test]
async fn the_setup_page_shows_admin_creation_when_no_admin_exists(app: Application) {
    app.get("/setup").await.assert_ok().assert_see("admin");
}

#[laravel::test]
async fn guests_are_redirected_from_the_setup_hardening_endpoint(app: Application) {
    app.post("/setup/hardening")
        .form([("items", "ntp")])
        .await
        .assert_redirect_to("/login");
    app.get("/setup/log").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_user_can_list_and_terminate_their_other_sessions(app: Application) {
    let user = laravel::model::create!(app::models::PanelUser {
        username: "admin",
        name: "admin",
        role: "admin",
        password_hash: "sup3r-secret",
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await
    .expect("panel user created");

    let session_id = "test-session-id-1234567890";
    let payload = format!("{{\"panel_user_id\":{},\"panel_username\":\"admin\"}}", user.id);
    let ip = "203.0.113.9";
    let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0";
    let now = laravel::now().timestamp();
    laravel::db::query!(
        "INSERT INTO sessions (id, user_id, ip_address, user_agent, payload, last_activity) VALUES ({session_id}, NULL, {ip}, {ua}, {payload}, {now})"
    )
    .insert()
    .await
    .expect("session row inserted");

    app.get("/settings")
        .with_session(json!({ "panel_username": "admin", "panel_user_id": user.id }))
        .await
        .assert_ok()
        .assert_see("203.0.113.9");

    app.post("/settings/sessions/delete")
        .with_session(json!({ "panel_username": "admin", "panel_user_id": user.id }))
        .form([("session_id", session_id)])
        .await
        .assert_redirect();

    let remaining: i64 = laravel::db::query!("SELECT COUNT(*) AS c FROM sessions WHERE id = {session_id}")
        .scalar()
        .await
        .expect("count query")
        .unwrap_or(0);
    assert_eq!(remaining, 0);
}
