use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Clone, Default)]
struct Site {
    names: Vec<String>,
    ports: Vec<u16>,
    listen_ip: Option<String>,
    root: Option<String>,
    index: Vec<String>,
    whole_proxy: Option<String>,
    proxies: Vec<(String, String)>,
    php_socket: Option<String>,
    redirects: Vec<(String, String, bool)>,
    try_files: Option<String>,
    access_log: Option<String>,
    ssl_cert: Option<String>,
    ssl_key: Option<String>,
    // Header respons tanpa syarat: (nama, nilai, always)
    headers: Vec<(String, String, bool)>,
    // Header khusus blok CORS preflight OPTIONS, mis. blok if Nginx.
    cors_headers: Vec<(String, String, bool)>,
    cors_status: Option<u16>,
    // Definisi named matcher Caddy (@nama -> isi), hanya untuk parsing.
    matchers: Vec<(String, String)>,
    notes: Vec<String>,
}

fn strip_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (i, c) in line.char_indices() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return &line[..i],
            _ => {}
        }
    }
    line
}

fn split_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    for c in text.chars() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

struct Stmt {
    header: String,
    body: Option<String>,
}

fn parse_statements(content: &str) -> Vec<Stmt> {
    let cleaned: String = content.lines().map(strip_comment).collect::<Vec<_>>().join("\n");
    let chars: Vec<char> = cleaned.chars().collect();
    let mut stmts = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        let mut in_single = false;
        let mut in_double = false;
        while i < chars.len() {
            let c = chars[i];
            match c {
                '\'' if !in_double => in_single = !in_single,
                '"' if !in_single => in_double = !in_double,
                '{' | ';' if !in_single && !in_double => break,
                _ => {}
            }
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let header: String = chars[start..i].iter().collect::<String>().trim().to_string();
        if chars[i] == ';' {
            i += 1;
            if !header.is_empty() {
                stmts.push(Stmt { header, body: None });
            }
            continue;
        }
        // '{' -> capture balanced body
        i += 1;
        let body_start = i;
        let mut depth = 1i32;
        let mut in_single = false;
        let mut in_double = false;
        while i < chars.len() && depth > 0 {
            match chars[i] {
                '\'' if !in_double => in_single = !in_single,
                '"' if !in_single => in_double = !in_double,
                '{' if !in_single && !in_double => depth += 1,
                '}' if !in_single && !in_double => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
            i += 1;
        }
        let body: String = chars[body_start..i].iter().collect();
        if i < chars.len() {
            i += 1; // consume '}'
        }
        stmts.push(Stmt {
            header,
            body: Some(body),
        });
    }

    stmts
}

fn find_sites(statements: Vec<Stmt>) -> Vec<Stmt> {
    let mut servers = Vec::new();
    for stmt in statements {
        if stmt.header == "http" {
            if let Some(body) = stmt.body {
                servers.extend(find_sites(parse_statements(&body)));
            }
        } else if stmt.header == "server" && stmt.body.is_some() {
            servers.push(stmt);
        }
    }
    servers
}

fn parse_add_header_tokens(tokens: &[String]) -> Option<(String, String, bool)> {
    if tokens.len() < 3 || tokens[0] != "add_header" {
        return None;
    }
    let always = tokens.last().map(|t| t == "always").unwrap_or(false);
    let value_end = if always { tokens.len() - 1 } else { tokens.len() };
    if value_end < 3 {
        return None;
    }
    Some((tokens[1].clone(), tokens[2..value_end].join(" "), always))
}

fn is_options_if(header: &str) -> bool {
    let header = header.trim();
    header.starts_with("if") && header.contains("$request_method") && header.to_uppercase().contains("OPTIONS")
}

/// Parse isi blok `if ($request_method = 'OPTIONS') { ... }` di Nginx:
/// kumpulkan add_header menjadi header CORS dan status return.
fn parse_nginx_cors_block(body: &str, site: &mut Site) {
    for stmt in parse_statements(body) {
        let tokens = split_tokens(&stmt.header);
        match tokens.first().map(|t| t.as_str()) {
            Some("add_header") => {
                if let Some(header) = parse_add_header_tokens(&tokens) {
                    site.cors_headers.push(header);
                }
            }
            Some("return") if tokens.len() >= 2 => {
                if let Ok(status) = tokens[1].parse::<u16>() {
                    site.cors_status = Some(status);
                }
            }
            _ => {
                site.notes.push("direktif di blok if OPTIONS dilewati".to_string());
            }
        }
    }
    if site.cors_status.is_none() && !site.cors_headers.is_empty() {
        site.cors_status = Some(204);
    }
}

fn parse_nginx(content: &str) -> Vec<Site> {
    let servers = find_sites(parse_statements(content));
    servers
        .into_iter()
        .map(|server| {
            let mut site = Site::default();
            let body = server.body.unwrap_or_default();
            for stmt in parse_statements(&body) {
                let tokens = split_tokens(&stmt.header);
                if tokens.len() >= 2 && stmt.body.is_none() {
                    match tokens[0].as_str() {
                        "listen" => {
                            let value = &tokens[1];
                            let (ip, port) = match value.rsplit_once(':') {
                                Some((ip, port)) => (Some(ip.to_string()), port.to_string()),
                                None => (None, value.clone()),
                            };
                            if ip.as_ref().is_some_and(|ip| ip != "0.0.0.0" && ip != "[::]") {
                                site.listen_ip = ip;
                            }
                            if let Ok(port) = port.parse::<u16>()
                                && !site.ports.contains(&port)
                            {
                                site.ports.push(port);
                            }
                            if tokens.iter().any(|t| t == "ssl") && !site.ports.contains(&443) {
                                site.ports.push(443);
                            }
                        }
                        "server_name" => site.names = tokens[1..].to_vec(),
                        "root" => site.root = Some(tokens[1].clone()),
                        "index" => site.index = tokens[1..].to_vec(),
                        "access_log" => site.access_log = Some(tokens[1].clone()),
                        "add_header" => {
                            if let Some(header) = parse_add_header_tokens(&tokens) {
                                site.headers.push(header);
                            }
                        }
                        "ssl_certificate" => site.ssl_cert = Some(tokens[1].clone()),
                        "ssl_certificate_key" => site.ssl_key = Some(tokens[1].clone()),
                        "return" if tokens.len() >= 3 && (tokens[1] == "301" || tokens[1] == "302") => {
                            site.redirects.push(("/".to_string(), tokens[2].clone(), true));
                        }
                        _ => {}
                    }
                } else if tokens.first().map(|t| t.as_str()) == Some("if") {
                    let inner = stmt.body.unwrap_or_default();
                    if is_options_if(&stmt.header) {
                        parse_nginx_cors_block(&inner, &mut site);
                    } else {
                        site.notes.push(format!("blok if dilewati: {}", stmt.header));
                    }
                } else if tokens.first().map(|t| t.as_str()) == Some("location") {
                    let inner = stmt.body.unwrap_or_default();
                    let inner_stmts = parse_statements(&inner);
                    let matcher = tokens[1..].join(" ");
                    for inner_stmt in &inner_stmts {
                        let itokens = split_tokens(&inner_stmt.header);
                        match itokens.first().map(|t| t.as_str()) {
                            Some("proxy_pass") if itokens.len() >= 2 => {
                                let url = itokens[1].clone();
                                if matcher == "/" {
                                    site.whole_proxy = Some(url);
                                } else if !matcher.starts_with('~') {
                                    let path = matcher.trim_start_matches(['=', '^', '~']).trim();
                                    site.proxies.push((path.to_string(), url));
                                } else {
                                    site.notes.push(format!("location regex proxy dilewati: {matcher}"));
                                }
                            }
                            Some("fastcgi_pass") if itokens.len() >= 2 => {
                                site.php_socket = Some(itokens[1].clone());
                            }
                            Some("try_files") => {
                                let value = itokens[1..].join(" ");
                                if value.contains("/index.html") {
                                    site.try_files = Some(value);
                                }
                            }
                            Some("return") if itokens.len() >= 3 => {
                                let exact = matcher.starts_with('=');
                                let path = matcher.trim_start_matches(['=', '^', '~']).trim().to_string();
                                if !path.is_empty() && path != "~" {
                                    site.redirects.push((path, itokens[2].clone(), exact));
                                }
                            }
                            Some("auth_basic") => {
                                site.notes.push("autentikasi basic di location dilewati".to_string());
                            }
                            Some("add_header") => {
                                site.notes.push("add_header di location dilewati".to_string());
                            }
                            Some("if") if is_options_if(&inner_stmt.header) => {
                                let inner = inner_stmt.body.as_deref().unwrap_or_default();
                                parse_nginx_cors_block(inner, &mut site);
                                site.notes
                                    .push("blok CORS OPTIONS di location diterapkan ke seluruh situs".to_string());
                            }
                            _ => {}
                        }
                    }
                }
            }
            if site.ports.is_empty() {
                site.ports.push(80);
            }
            site
        })
        .collect()
}

fn parse_apache(content: &str) -> Vec<Site> {
    let lower = content.to_lowercase();
    let mut sites: Vec<Site> = Vec::new();
    let mut search_from = 0usize;

    while let Some(rel) = lower[search_from..].find("<virtualhost") {
        let block_start = search_from + rel;
        let Some(open_end) = content[block_start..].find('>') else {
            break;
        };
        let header = &content[block_start + "<virtualhost".len()..block_start + open_end];
        let Some(close_rel) = lower[block_start..].find("</virtualhost>") else {
            break;
        };
        let block = &content[block_start + open_end + 1..block_start + close_rel];
        search_from = block_start + close_rel + "</virtualhost>".len();

        let mut site = Site::default();
        if let Some((_, port)) = header.rsplit_once(':') {
            if let Ok(port) = port.trim().trim_matches('>').parse::<u16>() {
                site.ports.push(port);
            }
            let ip = header.trim().rsplit(':').nth(1).unwrap_or_default().trim();
            if !ip.is_empty() && ip != "*" {
                site.listen_ip = Some(ip.to_string());
            }
        }

        let mut in_options_if = false;

        for raw_line in block.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            let tokens = split_tokens(line);
            if tokens.is_empty() {
                continue;
            }
            let lower_line = line.to_lowercase();
            if lower_line.starts_with("</if") {
                in_options_if = false;
            }
            if tokens[0].eq_ignore_ascii_case("<if")
                && line.to_uppercase().contains("OPTIONS")
                && line.contains("REQUEST_METHOD")
            {
                in_options_if = true;
            }
            match tokens[0].to_lowercase().as_str() {
                "servername" if tokens.len() >= 2 => {
                    if site.names.is_empty() {
                        site.names.push(tokens[1].clone());
                    }
                }
                "serveralias" => site.names.extend(tokens[1..].iter().cloned()),
                "documentroot" if tokens.len() >= 2 => site.root = Some(tokens[1].clone()),
                "directoryindex" => site.index = tokens[1..].to_vec(),
                "errorlog" if tokens.len() >= 2 => site.notes.push(format!("error log: {}", tokens[1])),
                "customlog" if tokens.len() >= 2 => site.access_log = Some(tokens[1].clone()),
                "header" => {
                    let mut idx = 1usize;
                    let mut always = false;
                    if tokens.get(1).is_some_and(|t| t.eq_ignore_ascii_case("always")) {
                        always = true;
                        idx = 2;
                    }
                    let action = tokens.get(idx).map(|t| t.to_lowercase()).unwrap_or_default();
                    if matches!(action.as_str(), "set" | "add" | "append") && tokens.len() > idx + 2 {
                        let header = (tokens[idx + 1].clone(), tokens[idx + 2..].join(" "), always);
                        if in_options_if {
                            if site.cors_status.is_none() {
                                site.cors_status = Some(204);
                            }
                            site.cors_headers.push(header);
                        } else {
                            site.headers.push(header);
                        }
                    } else if action == "unset" {
                        site.notes.push(format!("Header unset dilewati: {}", line));
                    }
                }
                "proxypass" if tokens.len() >= 3 => {
                    let (path, url) = (tokens[1].clone(), tokens[2].clone());
                    if url == "!" {
                        // pengecualian lokal, abaikan
                    } else if url.contains("fcgi://") || url.contains("unix:") {
                        if let Some(socket) = extract_apache_socket(&url) {
                            site.php_socket = Some(socket);
                        }
                    } else if path == "/" {
                        site.whole_proxy = Some(url);
                    } else {
                        site.proxies.push((path, url));
                    }
                }
                "redirect" if tokens.len() >= 3 => {
                    let (code, path, dest) = if tokens.len() >= 4 {
                        (tokens[1].clone(), tokens[2].clone(), tokens[3].clone())
                    } else {
                        ("301".to_string(), tokens[1].clone(), tokens[2].clone())
                    };
                    site.redirects.push((path, dest, code == "301"));
                }
                "redirectmatch" if tokens.len() >= 3 => {
                    site.notes.push(format!("RedirectMatch dilewati: {}", line));
                }
                "rewriterule" => site
                    .notes
                    .push("RewriteRule kompleks dilewati — periksa manual".to_string()),
                "sslcertificatefile" if tokens.len() >= 2 => site.ssl_cert = Some(tokens[1].clone()),
                "sslcertificatekeyfile" if tokens.len() >= 2 => site.ssl_key = Some(tokens[1].clone()),
                "sethandler" => {
                    if let Some(socket) = extract_apache_socket(line) {
                        site.php_socket = Some(socket);
                    }
                }
                _ => {
                    if line.to_lowercase().contains("proxy:unix:")
                        && let Some(socket) = extract_apache_socket(line)
                    {
                        site.php_socket = Some(socket);
                    }
                }
            }
        }
        if site.ports.is_empty() {
            site.ports.push(80);
        }

        // Gabung blok dengan ServerName sama (80 + 443).
        let key = site.names.first().cloned().unwrap_or_default();
        if let Some(existing) = sites
            .iter_mut()
            .find(|s: &&mut Site| s.names.first().cloned().unwrap_or_default() == key && !key.is_empty())
        {
            for port in site.ports {
                if !existing.ports.contains(&port) {
                    existing.ports.push(port);
                }
            }
            if existing.root.is_none() {
                existing.root = site.root;
            }
            if existing.php_socket.is_none() {
                existing.php_socket = site.php_socket;
            }
            if existing.ssl_cert.is_none() {
                existing.ssl_cert = site.ssl_cert;
            }
            if existing.ssl_key.is_none() {
                existing.ssl_key = site.ssl_key;
            }
            existing.headers.extend(site.headers);
            existing.cors_headers.extend(site.cors_headers);
            if existing.cors_status.is_none() {
                existing.cors_status = site.cors_status;
            }
            existing.notes.extend(site.notes);
        } else {
            sites.push(site);
        }
    }

    sites
}

fn extract_apache_socket(text: &str) -> Option<String> {
    let start = text.find("unix:")? + "unix:".len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| c == '|' || c == '"' || c.is_whitespace())
        .unwrap_or(rest.len());
    let socket = rest[..end].trim();
    (!socket.is_empty()).then(|| socket.to_string())
}

fn capture_block(lines: &[String], mut i: usize) -> (String, usize) {
    // i menunjuk baris pertama isi blok; kumpulkan sampai penutup seimbang.
    let mut depth = 1i32;
    let mut inner: Vec<String> = Vec::new();
    while i < lines.len() {
        let line = &lines[i];
        i += 1;
        let opens = line.matches('{').count() as i32;
        let closes = line.matches('}').count() as i32;
        depth += opens - closes;
        if depth <= 0 {
            break;
        }
        inner.push(line.clone());
    }
    (inner.join("\n"), i)
}

fn parse_caddy(content: &str) -> Vec<Site> {
    let lines: Vec<String> = content.lines().map(str::to_string).collect();
    let mut sites = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        // Kumpulkan header situs sampai baris berisi '{'.
        let mut header = String::new();
        let mut found_open = false;
        while i < lines.len() {
            let line = lines[i].trim();
            i += 1;
            if line.contains('{') {
                header.push_str(line.split('{').next().unwrap_or_default());
                found_open = true;
                break;
            }
            header.push_str(line);
            header.push(' ');
        }
        if !found_open {
            break;
        }
        let (body, next) = capture_block(&lines, i);
        i = next;

        if header.trim().is_empty() {
            // Blok opsi global Caddy, bukan situs.
            continue;
        }

        let mut site = Site::default();
        for address in header.split(',') {
            let address = address.trim();
            if address.is_empty() {
                continue;
            }
            let (scheme, rest) = match address.split_once("://") {
                Some((scheme, rest)) => (Some(scheme.to_string()), rest),
                None => (None, address),
            };
            let host_port = rest.split('/').next().unwrap_or(rest);
            let (host, port) = match host_port.rsplit_once(':') {
                Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() => {
                    (host.to_string(), port.parse::<u16>().ok())
                }
                _ => (host_port.to_string(), None),
            };
            if !host.is_empty() && host != "*" {
                site.names.push(host);
            }
            match (scheme.as_deref(), port) {
                (Some("https"), None) => site.ports.push(443),
                (Some("http"), None) => site.ports.push(80),
                (_, Some(port)) => {
                    if !site.ports.contains(&port) {
                        site.ports.push(port);
                    }
                }
                _ => site.ports.push(80),
            }
        }

        parse_caddy_directives(&body, "", &mut site);
        if site.ports.is_empty() {
            site.ports.push(80);
        }
        sites.push(site);
    }

    sites
}

fn looks_like_cert_path(token: &str) -> bool {
    token.starts_with('/')
        || [".pem", ".crt", ".cer", ".cert"]
            .iter()
            .any(|suffix| token.ends_with(suffix))
}

fn looks_like_key_path(token: &str) -> bool {
    token.starts_with('/') || token.ends_with(".key") || token.ends_with(".pem")
}

fn is_options_matcher(site: &Site, handle_prefix: &str) -> bool {
    if !handle_prefix.starts_with('@') {
        return false;
    }
    let lower = handle_prefix.to_lowercase();
    if lower.contains("option") || lower.contains("preflight") {
        return true;
    }
    site.matchers
        .iter()
        .any(|(name, def)| name == handle_prefix && def.to_uppercase().contains("OPTIONS"))
}

fn parse_caddy_directives(body: &str, handle_prefix: &str, site: &mut Site) {
    let lines: Vec<String> = body.lines().map(str::to_string).collect();
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = strip_comment(lines[i].trim()).trim().to_string();
        i += 1;
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.ends_with('{') {
            let header = trimmed.trim_end_matches('{').trim();
            let tokens = split_tokens(header);
            let (inner, next) = capture_block(&lines, i);
            i = next;
            match tokens.first().map(|t| t.as_str()) {
                Some("handle") => {
                    let matcher = tokens.get(1).cloned().unwrap_or_default();
                    let prefix = matcher.trim_end_matches("/*").trim_end_matches('*').to_string();
                    parse_caddy_directives(&inner, &prefix, site);
                }
                Some("log") => {
                    if let Some(pos) = inner.find("output file") {
                        let rest = inner[pos + "output file".len()..].trim_start();
                        if let Some(path) = rest.split_whitespace().next() {
                            site.access_log = Some(path.trim_end_matches('}').to_string());
                        }
                    }
                }
                Some("tls") => {
                    site.notes.push("pengaturan tls (blok) dilewati".to_string());
                }
                Some(name) if name.starts_with('@') => {
                    site.matchers.push((name.to_string(), inner.clone()));
                }
                _ => {}
            }
            continue;
        }

        let tokens = split_tokens(&trimmed);
        if tokens.is_empty() {
            continue;
        }
        match tokens[0].as_str() {
            "root" if tokens.len() >= 3 => site.root = Some(tokens[2].clone()),
            "reverse_proxy" => {
                let upstream = tokens.last().cloned().unwrap_or_default();
                if !handle_prefix.is_empty() {
                    site.proxies.push((handle_prefix.to_string(), upstream));
                } else if tokens.len() >= 3 && (tokens[1].starts_with('/') || tokens[1].starts_with('@')) {
                    let matcher = tokens[1].trim_end_matches("/*").trim_end_matches('*').to_string();
                    site.proxies.push((matcher, upstream));
                } else {
                    site.whole_proxy = Some(upstream);
                }
            }
            "php_fastcgi" if tokens.len() >= 2 => {
                site.php_socket = Some(tokens[1].clone());
            }
            "try_files" if tokens.len() >= 2 => {
                site.try_files = Some(tokens[1..].join(" "));
            }
            "redir" if tokens.len() >= 3 => {
                let (from, to) = if tokens.len() >= 4 && !handle_prefix.is_empty() {
                    (handle_prefix.to_string(), tokens[2].clone())
                } else if tokens.len() >= 4 {
                    (tokens[1].clone(), tokens[2].clone())
                } else {
                    (handle_prefix.to_string(), tokens[1].clone())
                };
                site.redirects.push((from, to, true));
            }
            "header" if tokens.len() >= 3 => {
                let header = (tokens[1].clone(), tokens[2..].join(" "), false);
                if is_options_matcher(site, handle_prefix) {
                    site.cors_headers.push(header);
                } else if handle_prefix.is_empty() {
                    site.headers.push(header);
                } else {
                    site.notes.push(format!("header di {handle_prefix} dilewati"));
                }
            }
            "respond" if is_options_matcher(site, handle_prefix) => {
                if let Some(last) = tokens.last()
                    && let Ok(status) = last.parse::<u16>()
                {
                    site.cors_status = Some(status);
                }
                if site.cors_status.is_none() {
                    site.cors_status = Some(204);
                }
            }
            "respond" => site.notes.push("respond dilewati (body/status statis)".to_string()),
            "tls" => {
                if tokens.len() >= 3 && looks_like_cert_path(&tokens[1]) && looks_like_key_path(&tokens[2]) {
                    site.ssl_cert = Some(tokens[1].clone());
                    site.ssl_key = Some(tokens[2].clone());
                } else if tokens.get(1).is_some_and(|t| t == "internal") {
                    site.notes.push("tls internal (CA internal Caddy) dilewati".to_string());
                } else {
                    site.notes.push("pengaturan tls dilewati".to_string());
                }
            }
            _ => {}
        }
    }
}

fn format_caddy(text: &str) -> String {
    let mut child = match Command::new("caddy")
        .arg("fmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return text.to_string(),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    match child.wait_with_output() {
        Ok(out) if out.status.success() && !out.stdout.is_empty() => String::from_utf8_lossy(&out.stdout).to_string(),
        _ => text.to_string(),
    }
}

fn nginx_quote(value: &str) -> String {
    if value.contains('\'') {
        format!("\"{value}\"")
    } else {
        format!("'{value}'")
    }
}

fn caddy_value(value: &str) -> String {
    if value.is_empty() || value.chars().any(|c| c.is_whitespace() || c == ';') {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

fn apache_header_line(name: &str, value: &str, always: bool, indent: &str) -> String {
    let clean = value.replace('"', "");
    if always {
        format!("{indent}Header always set {name} \"{clean}\"\n")
    } else {
        format!("{indent}Header set {name} \"{clean}\"\n")
    }
}

fn has_cors(site: &Site) -> bool {
    !site.cors_headers.is_empty() || site.cors_status.is_some()
}

fn to_caddy(sites: &[Site]) -> String {
    let mut out = String::new();
    for site in sites {
        for note in &site.notes {
            out.push_str(&format!("# NOTE(RustMin): {note}\n"));
        }
        let use_https = site.ports.contains(&443);
        let addresses: Vec<String> = site
            .names
            .iter()
            .map(|name| {
                if use_https {
                    format!("https://{name}")
                } else if site.ports.first().is_some_and(|p| *p != 80) {
                    format!("{name}:{}", site.ports.first().unwrap_or(&80))
                } else {
                    name.clone()
                }
            })
            .collect();
        let addresses = if addresses.is_empty() {
            vec![format!(":{}", site.ports.first().copied().unwrap_or(80))]
        } else {
            addresses
        };
        out.push_str(&format!("{} {{\n", addresses.join(", ")));
        if let Some(root) = &site.root {
            out.push_str(&format!("\troot * {root}\n"));
        }
        match (&site.ssl_cert, &site.ssl_key) {
            (Some(cert), Some(key)) => {
                out.push_str(&format!("\ttls {cert} {key}\n"));
            }
            (Some(_), None) | (None, Some(_)) => {
                out.push_str("\t# NOTE(RustMin): path sertifikat/key tidak lengkap — tambahkan baris tls manual\n");
            }
            (None, None) => {}
        }
        out.push_str("\tencode gzip\n");
        for (name, value, _always) in &site.headers {
            out.push_str(&format!("\theader {name} {}\n", caddy_value(value)));
        }
        if has_cors(site) {
            out.push_str("\n\t@options {\n\t\tmethod OPTIONS\n\t}\n");
            out.push_str("\thandle @options {\n");
            for (name, value, _always) in &site.cors_headers {
                out.push_str(&format!("\t\theader {name} {}\n", caddy_value(value)));
            }
            out.push_str(&format!("\t\trespond \"\" {}\n", site.cors_status.unwrap_or(204)));
            out.push_str("\t}\n");
        }
        let mut proxies = site.proxies.clone();
        proxies.sort_by_key(|proxy| std::cmp::Reverse(proxy.0.len()));
        for (path, url) in &proxies {
            out.push_str(&format!("\treverse_proxy {}/* {}\n", path.trim_end_matches('/'), url));
        }
        if let Some(proxy) = &site.whole_proxy {
            out.push_str(&format!("\treverse_proxy {}\n", proxy.trim_end_matches('/')));
        }
        if let Some(socket) = &site.php_socket {
            let normalized = normalize_socket(socket);
            let upstream = if normalized.starts_with('/') {
                format!("unix/{normalized}")
            } else {
                normalized
            };
            out.push_str(&format!("\tphp_fastcgi {upstream}\n"));
        }
        if let Some(try_files) = &site.try_files {
            out.push_str(&format!("\ttry_files {try_files}\n"));
        }
        for (path, dest, exact) in &site.redirects {
            if *exact {
                out.push_str(&format!("\tredir {} {} 301\n", path, dest));
            } else {
                out.push_str(&format!("\tredir {} {} 301\n", path.trim_end_matches('/'), dest));
            }
        }
        out.push_str("\tfile_server\n");
        out.push_str("}\n\n");
    }
    format_caddy(out.trim_end())
}

fn proxy_url(url: &str) -> String {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else {
        format!("http://{url}")
    }
}

fn normalize_socket(socket: &str) -> String {
    let stripped = socket
        .strip_prefix("unix:")
        .or_else(|| socket.strip_prefix("unix").filter(|rest| rest.starts_with('/')))
        .unwrap_or(socket);
    if stripped.starts_with('/') {
        format!("/{}", stripped.trim_start_matches('/'))
    } else {
        stripped.to_string()
    }
}

fn nginx_add_header(name: &str, value: &str, always: bool, indent: &str) -> String {
    if always {
        format!("{indent}add_header {name} {} always;\n", nginx_quote(value))
    } else {
        format!("{indent}add_header {name} {};\n", nginx_quote(value))
    }
}

/// Blok CORS untuk di dalam `location` — Nginx melarang add_header di
/// dalam `if` level server, jadi blok ini tidak boleh di level server.
fn nginx_cors_block(site: &Site) -> String {
    let mut out = String::from("\t\tif ($request_method = 'OPTIONS') {\n");
    for (name, value, always) in &site.cors_headers {
        out.push_str(&nginx_add_header(name, value, *always, "\t\t\t"));
    }
    out.push_str(&format!("\t\t\treturn {};\n", site.cors_status.unwrap_or(204)));
    out.push_str("\t\t}\n");
    out
}

fn to_nginx(sites: &[Site]) -> String {
    let mut out = String::new();
    for site in sites {
        for note in &site.notes {
            out.push_str(&format!("# NOTE(RustMin): {note}\n"));
        }
        out.push_str("server {\n");
        let listen_ip = site.listen_ip.clone().unwrap_or_default();
        let prefix = if listen_ip.is_empty() {
            String::new()
        } else {
            format!("{listen_ip}:")
        };
        let ssl = site.ports.contains(&443);
        for port in &site.ports {
            if *port == 443 && ssl {
                out.push_str(&format!("\tlisten {prefix}443 ssl http2;\n"));
            } else {
                out.push_str(&format!("\tlisten {prefix}{port};\n"));
            }
        }
        let server_name = if site.names.is_empty() {
            "_".to_string()
        } else {
            site.names.join(" ")
        };
        out.push_str(&format!("\tserver_name {server_name};\n"));
        if let Some(root) = &site.root {
            out.push_str(&format!("\troot {root};\n"));
        }
        if !site.index.is_empty() {
            out.push_str(&format!("\tindex {};\n", site.index.join(" ")));
        }
        if let Some(log) = &site.access_log {
            out.push_str(&format!("\taccess_log {log};\n"));
        }
        if ssl {
            if let Some(cert) = &site.ssl_cert {
                out.push_str(&format!("\tssl_certificate {cert};\n"));
            }
            if let Some(key) = &site.ssl_key {
                out.push_str(&format!("\tssl_certificate_key {key};\n"));
            }
            if site.ssl_cert.is_none() || site.ssl_key.is_none() {
                out.push_str(
                    "\t# NOTE(RustMin): path sertifikat/key SSL tidak ada di sumber — tambahkan ssl_certificate/ssl_certificate_key manual\n",
                );
            }
        }
        for (name, value, always) in &site.headers {
            out.push_str(&nginx_add_header(name, value, *always, "\t"));
        }
        for (path, dest, exact) in &site.redirects {
            if path == "/" {
                out.push_str(&format!("\treturn 301 {dest};\n"));
            } else if *exact {
                out.push_str(&format!("\tlocation = {path} {{ return 301 {dest}; }}\n"));
            } else {
                out.push_str(&format!("\tlocation {path} {{ return 301 {dest}; }}\n"));
            }
        }
        let cors_block = if has_cors(site) {
            nginx_cors_block(site)
        } else {
            String::new()
        };
        let mut cors_placed = false;

        if let Some(proxy) = &site.whole_proxy {
            if cors_block.is_empty() {
                out.push_str(&format!(
                    "\tlocation / {{ proxy_pass {}; proxy_http_version 1.1; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr; proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for; proxy_set_header X-Forwarded-Proto $scheme; }}\n",
                    proxy_url(proxy.trim_end_matches('/'))
                ));
            } else {
                out.push_str("\tlocation / {\n");
                out.push_str(&format!(
                    "\t\tproxy_pass {}; proxy_http_version 1.1; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr; proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for; proxy_set_header X-Forwarded-Proto $scheme;\n",
                    proxy_url(proxy.trim_end_matches('/'))
                ));
                out.push_str(&cors_block);
                out.push_str("\t}\n");
                cors_placed = true;
            }
        } else if site.root.is_some() {
            let try_files = site.try_files.clone().unwrap_or_else(|| "$uri $uri/ =404".to_string());
            if cors_block.is_empty() {
                out.push_str(&format!("\tlocation / {{ try_files {try_files}; }}\n"));
            } else {
                out.push_str("\tlocation / {\n");
                out.push_str(&format!("\t\ttry_files {try_files};\n"));
                out.push_str(&cors_block);
                out.push_str("\t}\n");
                cors_placed = true;
            }
        }
        for (index, (path, url)) in site.proxies.iter().enumerate() {
            if has_cors(site) && !cors_placed && index == 0 {
                out.push_str(&format!("\tlocation {} {{\n", path.trim_end_matches('/')));
                out.push_str(&format!(
                    "\t\tproxy_pass {}; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr;\n",
                    proxy_url(url.trim_end_matches('/'))
                ));
                out.push_str(&cors_block);
                out.push_str("\t}\n");
                cors_placed = true;
            } else {
                out.push_str(&format!(
                    "\tlocation {} {{ proxy_pass {}; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr; }}\n",
                    path.trim_end_matches('/'),
                    proxy_url(url.trim_end_matches('/'))
                ));
            }
        }
        if let Some(socket) = &site.php_socket {
            let normalized = normalize_socket(socket);
            let target = if normalized.starts_with('/') {
                format!("unix:{normalized}")
            } else {
                normalized
            };
            if has_cors(site) && !cors_placed {
                out.push_str("\tlocation ~ \\.php(/|$) {\n");
                out.push_str(&format!(
                    "\t\ttry_files $uri =404; fastcgi_pass {}; include fastcgi_params; fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n",
                    target
                ));
                out.push_str(&cors_block);
                out.push_str("\t}\n");
                cors_placed = true;
            } else {
                out.push_str(&format!(
                    "\tlocation ~ \\.php(/|$) {{ try_files $uri =404; fastcgi_pass {}; include fastcgi_params; fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name; }}\n",
                    target
                ));
            }
        }
        if has_cors(site) && !cors_placed {
            out.push_str("\tlocation / {\n");
            out.push_str(&cors_block);
            out.push_str("\t}\n");
        }
        out.push_str("}\n\n");
    }
    out.trim_end().to_string()
}

fn to_apache(sites: &[Site]) -> String {
    let mut out = String::new();
    for site in sites {
        for note in &site.notes {
            out.push_str(&format!("# NOTE(RustMin): {note}\n"));
        }
        let ssl = site.ports.contains(&443);
        for port in &site.ports {
            let host = site.listen_ip.clone().unwrap_or_else(|| "*".to_string());
            out.push_str(&format!("<VirtualHost {host}:{port}>\n"));
            if let Some(name) = site.names.first() {
                out.push_str(&format!("    ServerName {name}\n"));
            }
            if site.names.len() > 1 {
                out.push_str(&format!("    ServerAlias {}\n", site.names[1..].join(" ")));
            }
            if let Some(root) = &site.root {
                out.push_str(&format!("    DocumentRoot {root}\n"));
            }
            if !site.index.is_empty() {
                out.push_str(&format!("    DirectoryIndex {}\n", site.index.join(" ")));
            }
            if let Some(log) = &site.access_log {
                out.push_str(&format!("    CustomLog {log} combined\n"));
            }
            if *port == 443 && ssl {
                if site.ssl_cert.is_some() {
                    out.push_str("    SSLEngine on\n");
                }
                if let Some(cert) = &site.ssl_cert {
                    out.push_str(&format!("    SSLCertificateFile {}\n", cert));
                }
                if let Some(key) = &site.ssl_key {
                    out.push_str(&format!("    SSLCertificateKeyFile {}\n", key));
                }
                if site.ssl_cert.is_none() || site.ssl_key.is_none() {
                    out.push_str(
                        "    # NOTE(RustMin): path sertifikat/key SSL tidak ada di sumber — tambahkan SSLCertificateFile/SSLEngine manual\n",
                    );
                }
            }
            for (name, value, always) in &site.headers {
                out.push_str(&apache_header_line(name, value, *always, "    "));
            }
            if has_cors(site) {
                out.push_str("    <If \"%{REQUEST_METHOD} == 'OPTIONS'\">\n");
                for (name, value, always) in &site.cors_headers {
                    out.push_str(&apache_header_line(name, value, *always, "        "));
                }
                out.push_str("    </If>\n");
                out.push_str("    RewriteCond %{REQUEST_METHOD} OPTIONS\n");
                out.push_str(&format!(
                    "    RewriteRule .* - [R={},L]\n",
                    site.cors_status.unwrap_or(204)
                ));
            }
            for (path, dest, _exact) in &site.redirects {
                out.push_str(&format!("    Redirect 301 {} {}\n", path, dest));
            }
            if let Some(proxy) = &site.whole_proxy {
                out.push_str(&format!("    ProxyPass / {}\n", proxy_url(proxy.trim_end_matches('/'))));
                out.push_str(&format!(
                    "    ProxyPassReverse / {}\n",
                    proxy_url(proxy.trim_end_matches('/'))
                ));
            }
            for (path, url) in &site.proxies {
                out.push_str(&format!(
                    "    ProxyPass {} {}\n",
                    path,
                    proxy_url(url.trim_end_matches('/'))
                ));
                out.push_str(&format!(
                    "    ProxyPassReverse {} {}\n",
                    path,
                    proxy_url(url.trim_end_matches('/'))
                ));
            }
            if let Some(socket) = &site.php_socket {
                let normalized = normalize_socket(socket);
                let target = if normalized.starts_with('/') {
                    format!("unix:{normalized}")
                } else if normalized.contains(':') {
                    format!("fcgi://{normalized}")
                } else {
                    format!("unix:{normalized}")
                };
                out.push_str("    <FilesMatch \\.php$>\n");
                out.push_str(&format!("        SetHandler \"proxy:{target}|fcgi://localhost\"\n"));
                out.push_str("    </FilesMatch>\n");
            }
            out.push_str("</VirtualHost>\n\n");
        }
    }
    out.trim_end().to_string()
}

pub struct Conversion {
    pub text: String,
    pub notes: Vec<String>,
}

pub fn convert_detailed(from: &str, to: &str, content: &str) -> Result<Conversion, String> {
    if content.trim().is_empty() {
        return Err("Konten sumber kosong.".to_string());
    }
    if content.len() > 1_000_000 {
        return Err("Konten sumber terlalu besar (maksimal 1 MB).".to_string());
    }
    if from == to {
        return Err("Format asal dan tujuan sama.".to_string());
    }
    let sites: Vec<Site> = match from {
        "nginx" => parse_nginx(content),
        "apache" => parse_apache(content),
        "caddy" => parse_caddy(content),
        _ => return Err(format!("Format sumber tidak dikenal: {from}")),
    };
    if sites.is_empty()
        || sites
            .iter()
            .all(|s| s.names.is_empty() && s.root.is_none() && s.whole_proxy.is_none())
    {
        return Err("Tidak ada konfigurasi server yang dapat dikenali dari konten sumber.".to_string());
    }
    let notes: Vec<String> = sites.iter().flat_map(|site| site.notes.iter().cloned()).collect();
    let text = match to {
        "caddy" => to_caddy(&sites),
        "nginx" => to_nginx(&sites),
        "apache" => to_apache(&sites),
        _ => return Err(format!("Format tujuan tidak dikenal: {to}")),
    };
    Ok(Conversion { text, notes })
}

pub fn convert(from: &str, to: &str, content: &str) -> Result<String, String> {
    convert_detailed(from, to, content).map(|conversion| conversion.text)
}

#[cfg(test)]
mod tests {
    use super::convert;

    const NGINX_SAMPLE: &str = "server {\n listen 80;\n server_name example.com www.example.com;\n root /home/example/public_html;\n index index.php index.html;\n access_log /var/log/virtualmin/example.com_access_log;\n location / { try_files $uri $uri/ =404; }\n location /api/ { proxy_pass http://127.0.0.1:3000/; }\n location ~ \\.php(/|$) { try_files $uri =404; fastcgi_pass unix:/run/php/php8.4-fpm-example.sock; }\n}\n";

    const CADDY_SAMPLE: &str = "example.com {\n root * /home/example/public_html\n reverse_proxy /api/* 127.0.0.1:3000\n php_fastcgi unix//run/php/php8.4-fpm-example.sock\n file_server\n}\n";

    #[test]
    fn nginx_to_caddy_keeps_core_directives() {
        let out = convert("nginx", "caddy", NGINX_SAMPLE).expect("converts");
        assert!(out.contains("example.com"), "{out}");
        assert!(out.contains("root * /home/example/public_html"), "{out}");
        assert!(out.contains("reverse_proxy /api/* http://127.0.0.1:3000"), "{out}");
        assert!(
            out.contains("php_fastcgi unix//run/php/php8.4-fpm-example.sock"),
            "{out}"
        );
    }

    #[test]
    fn caddy_to_nginx_keeps_core_directives() {
        let out = convert("caddy", "nginx", CADDY_SAMPLE).expect("converts");
        assert!(out.contains("server_name example.com;"), "{out}");
        assert!(out.contains("root /home/example/public_html;"), "{out}");
        assert!(out.contains("proxy_pass http://127.0.0.1:3000;"), "{out}");
        assert!(
            out.contains("fastcgi_pass unix:/run/php/php8.4-fpm-example.sock;"),
            "{out}"
        );
    }

    #[test]
    fn caddy_to_apache_and_nginx_to_apache() {
        let apache = convert("caddy", "apache", CADDY_SAMPLE).expect("converts");
        assert!(apache.contains("<VirtualHost *:80>"), "{apache}");
        assert!(apache.contains("ServerName example.com"), "{apache}");
        assert!(apache.contains("DocumentRoot /home/example/public_html"), "{apache}");
        assert!(apache.contains("ProxyPass /api http://127.0.0.1:3000"), "{apache}");

        let via_nginx = convert("nginx", "apache", NGINX_SAMPLE).expect("converts");
        assert!(
            via_nginx.contains("ProxyPass /api") && via_nginx.contains("http://127.0.0.1:3000"),
            "{via_nginx}"
        );
        assert!(via_nginx.contains("SetHandler"), "{via_nginx}");
    }

    #[test]
    fn apache_to_caddy_extracts_socket() {
        let sample = "<VirtualHost *:80>\n ServerName example.com\n DocumentRoot /home/example/public_html\n ProxyPass /api http://127.0.0.1:3000\n <FilesMatch \\.php$>\n SetHandler \"proxy:unix:/run/php/php8.4-fpm-example.sock|fcgi://localhost\"\n </FilesMatch>\n</VirtualHost>\n";
        let out = convert("apache", "caddy", sample).expect("converts");
        assert!(out.contains("example.com"), "{out}");
        assert!(
            out.contains("php_fastcgi unix//run/php/php8.4-fpm-example.sock"),
            "{out}"
        );
    }

    #[test]
    fn apache_to_nginx_keeps_core_directives() {
        let sample = "<VirtualHost *:80>\n ServerName example.com\n ServerAlias www.example.com\n DocumentRoot /home/example/public_html\n DirectoryIndex index.php index.html\n ProxyPass /api http://127.0.0.1:3000\n <FilesMatch \\.php$>\n SetHandler \"proxy:unix:/run/php/php8.4-fpm-example.sock|fcgi://localhost\"\n </FilesMatch>\n</VirtualHost>\n";
        let out = convert("apache", "nginx", sample).expect("converts");
        assert!(out.contains("listen 80;"), "{out}");
        assert!(out.contains("server_name example.com www.example.com;"), "{out}");
        assert!(out.contains("root /home/example/public_html;"), "{out}");
        assert!(out.contains("index index.php index.html;"), "{out}");
        assert!(out.contains("proxy_pass http://127.0.0.1:3000;"), "{out}");
        assert!(
            out.contains("fastcgi_pass unix:/run/php/php8.4-fpm-example.sock;"),
            "{out}"
        );
    }

    #[test]
    fn multiple_sites_are_all_converted() {
        let sample = "server {\n listen 80;\n server_name one.example.com;\n root /var/www/one;\n}\nserver {\n listen 80;\n server_name two.example.com;\n root /var/www/two;\n}\n";
        let out = convert("nginx", "caddy", sample).expect("converts");
        assert!(out.contains("one.example.com"), "{out}");
        assert!(out.contains("two.example.com"), "{out}");
        assert!(out.contains("root * /var/www/one"), "{out}");
        assert!(out.contains("root * /var/www/two"), "{out}");
    }

    const NGINX_CORS_SAMPLE: &str = "server {\n listen 80;\n server_name example.com;\n root /var/www/example;\n add_header X-Frame-Options 'DENY' always;\n if ($request_method = 'OPTIONS') {\n add_header 'Access-Control-Allow-Origin' 'https://rumahmode.co.id' always;\n add_header 'Access-Control-Allow-Methods' 'GET, POST, PUT, DELETE, OPTIONS' always;\n add_header 'Access-Control-Allow-Headers' 'DNT,User-Agent,X-Requested-With,If-Modified-Since,Cache-Control,Content-Type,Range,Authorization' always;\n add_header 'Access-Control-Max-Age' 1728000;\n add_header 'Content-Type' 'text/plain; charset=utf-8';\n add_header 'Content-Length' 0;\n return 204;\n }\n location / { try_files $uri $uri/ =404; }\n}\n";

    #[test]
    fn nginx_cors_preflight_to_caddy_and_apache() {
        let caddy = convert("nginx", "caddy", NGINX_CORS_SAMPLE).expect("converts");
        assert!(caddy.contains("@options"), "{caddy}");
        assert!(caddy.contains("method OPTIONS"), "{caddy}");
        assert!(
            caddy.contains("header Access-Control-Allow-Origin https://rumahmode.co.id"),
            "{caddy}"
        );
        assert!(
            caddy.contains("header Access-Control-Allow-Methods \"GET, POST, PUT, DELETE, OPTIONS\""),
            "{caddy}"
        );
        assert!(caddy.contains("header X-Frame-Options DENY"), "{caddy}");
        assert!(caddy.contains("respond \"\" 204"), "{caddy}");

        let apache = convert("nginx", "apache", NGINX_CORS_SAMPLE).expect("converts");
        assert!(apache.contains("<If \"%{REQUEST_METHOD} == 'OPTIONS'\">"), "{apache}");
        assert!(
            apache.contains("Header always set Access-Control-Allow-Origin \"https://rumahmode.co.id\""),
            "{apache}"
        );
        assert!(
            apache.contains("Header set Access-Control-Max-Age \"1728000\""),
            "{apache}"
        );
        assert!(
            apache.contains("Header always set X-Frame-Options \"DENY\""),
            "{apache}"
        );
        assert!(apache.contains("RewriteRule .* - [R=204,L]"), "{apache}");
    }

    #[test]
    fn caddy_and_apache_cors_preflight_to_nginx() {
        let caddy_sample = "example.com {\n root * /var/www/example\n header X-Frame-Options DENY\n @options {\n method OPTIONS\n }\n handle @options {\n header Access-Control-Allow-Origin https://rumahmode.co.id\n header Access-Control-Allow-Methods \"GET, POST, OPTIONS\"\n respond \"\" 204\n }\n file_server\n}\n";
        let nginx = convert("caddy", "nginx", caddy_sample).expect("converts");
        assert!(nginx.contains("if ($request_method = 'OPTIONS')"), "{nginx}");
        assert!(
            nginx.contains("add_header Access-Control-Allow-Origin 'https://rumahmode.co.id';"),
            "{nginx}"
        );
        assert!(
            nginx.contains("add_header Access-Control-Allow-Methods 'GET, POST, OPTIONS';"),
            "{nginx}"
        );
        assert!(nginx.contains("add_header X-Frame-Options 'DENY';"), "{nginx}");
        assert!(nginx.contains("return 204;"), "{nginx}");

        let apache_sample = "<VirtualHost *:80>\n ServerName example.com\n DocumentRoot /var/www/example\n <If \"%{REQUEST_METHOD} == 'OPTIONS'\">\n Header always set Access-Control-Allow-Origin \"https://rumahmode.co.id\"\n Header set Access-Control-Max-Age \"1728000\"\n </If>\n</VirtualHost>\n";
        let nginx = convert("apache", "nginx", apache_sample).expect("converts");
        assert!(nginx.contains("if ($request_method = 'OPTIONS')"), "{nginx}");
        assert!(
            nginx.contains("add_header Access-Control-Allow-Origin 'https://rumahmode.co.id' always;"),
            "{nginx}"
        );
        assert!(
            nginx.contains("add_header Access-Control-Max-Age '1728000';"),
            "{nginx}"
        );
        assert!(nginx.contains("return 204;"), "{nginx}");
    }

    #[test]
    fn ssl_certificate_paths_convert_all_ways() {
        let nginx_sample = "server {\n listen 443 ssl;\n server_name example.com;\n ssl_certificate /etc/ssl/certs/example.com.crt;\n ssl_certificate_key /etc/ssl/private/example.com.key;\n root /var/www/example;\n}\n";
        let caddy_sample = "https://example.com {\n root * /var/www/example\n tls /etc/ssl/certs/example.com.crt /etc/ssl/private/example.com.key\n file_server\n}\n";
        let apache_sample = "<VirtualHost *:443>\n ServerName example.com\n DocumentRoot /var/www/example\n SSLEngine on\n SSLCertificateFile /etc/ssl/certs/example.com.crt\n SSLCertificateKeyFile /etc/ssl/private/example.com.key\n</VirtualHost>\n";
        let tls_line = "tls /etc/ssl/certs/example.com.crt /etc/ssl/private/example.com.key";

        let caddy = convert("nginx", "caddy", nginx_sample).expect("converts");
        assert!(caddy.contains("https://example.com"), "{caddy}");
        assert!(caddy.contains(tls_line), "{caddy}");

        let caddy_from_apache = convert("apache", "caddy", apache_sample).expect("converts");
        assert!(caddy_from_apache.contains(tls_line), "{caddy_from_apache}");

        let nginx = convert("caddy", "nginx", caddy_sample).expect("converts");
        assert!(nginx.contains("listen 443 ssl http2;"), "{nginx}");
        assert!(
            nginx.contains("ssl_certificate /etc/ssl/certs/example.com.crt;"),
            "{nginx}"
        );
        assert!(
            nginx.contains("ssl_certificate_key /etc/ssl/private/example.com.key;"),
            "{nginx}"
        );

        let nginx_from_apache = convert("apache", "nginx", apache_sample).expect("converts");
        assert!(
            nginx_from_apache.contains("ssl_certificate /etc/ssl/certs/example.com.crt;"),
            "{nginx_from_apache}"
        );

        let apache = convert("caddy", "apache", caddy_sample).expect("converts");
        assert!(apache.contains("<VirtualHost *:443>"), "{apache}");
        assert!(apache.contains("SSLEngine on"), "{apache}");
        assert!(
            apache.contains("SSLCertificateFile /etc/ssl/certs/example.com.crt"),
            "{apache}"
        );
        assert!(
            apache.contains("SSLCertificateKeyFile /etc/ssl/private/example.com.key"),
            "{apache}"
        );

        let apache_from_nginx = convert("nginx", "apache", nginx_sample).expect("converts");
        assert!(apache_from_nginx.contains("SSLEngine on"), "{apache_from_nginx}");
        assert!(
            apache_from_nginx.contains("SSLCertificateFile /etc/ssl/certs/example.com.crt"),
            "{apache_from_nginx}"
        );
    }

    #[test]
    fn rejects_empty_and_same_format() {
        assert!(convert("nginx", "caddy", "  ").is_err());
        assert!(convert("nginx", "nginx", NGINX_SAMPLE).is_err());
        assert!(convert("caddy", "caddy", CADDY_SAMPLE).is_err());
        assert!(convert("nginx", "caddy", "halo dunia bukan konfigurasi").is_err());
        assert!(convert("unknown", "caddy", NGINX_SAMPLE).is_err());
    }
}
