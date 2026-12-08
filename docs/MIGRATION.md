# Migrating from Virtualmin to RustMin

RustMin can run alongside Virtualmin indefinitely, but if you want to retire Virtualmin, existing domains
can be adopted into RustMin's native provisioning **in place**. This guide covers that process.

> **Make backups first.** Take a full server backup (and at minimum copies of `/etc/nginx`, `/etc/apache2`,
> `/etc/caddy`, `/etc/ssl/virtualmin`, `/var/lib/bind`, and each domain's home directory) before executing any
> migration. The migrator backs up every config file it rewrites and never deletes Virtualmin data, but a
> server-level backup is the only complete rollback for content and databases.

## Concepts

- **Adopt, don't recreate.** Migration registers the existing domain as a native RustMin virtual server.
  The system user, home directory, website content, databases, mailboxes, and BIND zone file are **preserved
  as-is** — nothing is re-provisioned from scratch.
- **What does change:** a native metadata row is created, the web-server configuration is rewritten in the
  target format (old file backed up by the writer), a native PHP-FPM pool is created when the domain had PHP,
  and the TLS certificate/key are copied to `/etc/ssl/rustmin/<domain>/`.
- **Virtualmin data is never deleted by the migrator.** Until you decommission it, Virtualmin remains fully
  intact and usable as a fallback.

## Step 1 — Dry-run each domain

1. Open **Virtual Servers**, select the domain, switch to the **Migrasi** tab.
2. Choose the target web server (defaults to the currently active one; any installed server can be chosen).
3. Click **Dry-run (pratinjau)** and read the live log. It reports, per domain:
   - detected user/home/IP/type and feature set,
   - the source config file found and whether conversion to the target format succeeds,
   - PHP handling (new FPM pool, or none when the domain had no PHP version),
   - whether a certificate will be copied (and from where),
   - whether the BIND zone already exists (kept) or would be created,
   - warnings (e.g. dropped features, incomplete certificates) and blockers (e.g. alias domains, whose target
     cannot be determined from Virtualmin data automatically — see Limitations).

Dry-run writes nothing: no database row, no config, no certificate, no pool. Verify with the log's final
`DRY-RUN selesai` line.

## Step 2 — Execute (pilot first)

1. Start with **one low-risk domain** (static site, no PHP, no mail). Click **Migrasi sekarang…** and confirm.
2. Follow the live log — every stage (record creation, certificate copy, web config write + validation,
   PHP pool, zone, SSL flag, final verification) logs success or the exact helper/verifier error.
3. Verify the pilot before continuing:
   - `curl -H 'Host: <domain>' http://127.0.0.1/` returns the site,
   - TLS presents the expected certificate (`openssl s_client` or the SSL tab),
   - databases/mail (if any) still work,
   - the Migrasi tab now reports the domain as already native.
4. Repeat per domain. Top-level domains first, then sub-servers (their parent link is recorded on the row).

If any stage fails, the migrator rolls back automatically: the pre-migration config is restored, the native
record, copied certificate, and new pool are removed, and the domain remains a working Virtualmin domain.

## What is preserved vs. rewritten

| Thing | Treatment |
|---|---|
| System user, home directory, website files | Preserved, untouched |
| MySQL/MariaDB & PostgreSQL databases and users | Untouched (manage afterwards via the Databases pages) |
| Mailboxes / Maildir data | Untouched (Postfix/Dovecot keep serving them) |
| BIND zone file (`/var/lib/bind/<domain>.hosts`) | Preserved; only created if missing and DNS feature is on |
| Web server config | Converted to the target format; previous file backed up by the writer (`*.bak.panel-<ts>`) |
| PHP execution | New native PHP-FPM pool (socket `/run/php/php<ver>-fpm-<pool>.sock`); legacy `fcgid`/mod_php modes become FPM |
| TLS certificate/key | Copied to `/etc/ssl/rustmin/<domain>/` and referenced from the new config |
| Access/error log paths | Virtualmin's `/var/log/virtualmin/<domain>_…` paths are kept by the converted config |

## Limitations to know before you start

- **Alias domains cannot be auto-migrated yet** — the alias target is stored in Virtualmin's own mapping files,
  not in the domain info the migrator reads. The dry-run reports this as a blocker; handle aliases manually
  (recreate them natively after migrating their target, or keep them on Virtualmin).
- **Sub-servers/subdomains** get their parent from the longest matching domain suffix; verify the parent shown
  in the dry-run log matches your Virtualmin structure.
- **Domains without a detected PHP version** migrate without a PHP-FPM pool (static hosting). If the old site
  actually runs PHP under a non-FPM handler, inspect the converted config and add a pool afterwards via the
  Web Configuration tab.
- **Expired certificates** (check the dry-run's SSL notes and the SSL tab expiry) should be renewed after
  migration via the SSL tab's Let's Encrypt flow — the copy step preserves whatever Virtualmin had, expiry
  included.
- Feature flags that RustMin does not model (reseller/plan limits, Virtualmin script-installer state, bandwidth
  accounting beyond what the OS enforces) are reported as notes in dry-run and **not** carried over.
  Mailbox-level operations (creating/deleting individual mail users) remain Virtualmin/Usermin territory;
  migrated domains keep receiving mail normally because Postfix/Dovecot are untouched.

## Step 3 — After all domains are migrated

1. Confirm every domain shows as native (Migrasi tab) and the website/mail/database checks above pass.
2. Keep Virtualmin installed but unused through an observation period (suggest at least 1–2 weeks), with
   RustMin as the only panel you actually operate.
3. Only then decommission: stop and disable the Webmin service, and uninstall Webmin/Virtualmin packages at
   your leisure. RustMin does not depend on them (see [Legacy Virtualmin coexistence](LEGACY-VIRTUALMIN.md)).

## Manual rollback after a successful migration

Automatic rollback covers failures *during* migration. To revert a domain that already migrated successfully:

1. Restore its pre-migration web config from the writer backup
   (`/etc/nginx/sites-available/<domain>.conf.bak.panel-<ts>` or the Apache equivalent; for Caddy targets,
   remove the `# BEGIN rustmin:<domain> … # END rustmin:<domain>` section from `/etc/caddy/Caddyfile`).
2. Delete the native record from the panel database
   (`DELETE FROM virtual_servers WHERE domain = '<domain>';` — take a database backup first).
3. Manage the domain from Virtualmin again. Do **not** delete the system user or home directory — they are the
   same ones Virtualmin uses.
