# Legacy Virtualmin coexistence

RustMin does **not** require Webmin or Virtualmin. This document describes the optional coexistence mode:
what still goes through the Virtualmin CLI, why, and how to exit it via migration.

> Panel authentication is fully local (see [Architecture — Authentication model](ARCHITECTURE.md#authentication-model)).
> Webmin accounts/passwords are never used to sign in to RustMin, and panel password changes never touch
> Webmin or Linux system passwords.

## Dispatch rule: native first, legacy second

Every virtual-server operation in `src/services/virtual_servers.rs` follows the same pattern:

1. Look up the domain in RustMin's native table (`virtual_servers`). If a row exists, the operation runs
   natively (`src/services/native_vs.rs`) — user/home handling, web config rendering, PHP-FPM pools, BIND
   zones, certificates, all owned by RustMin.
2. Otherwise the domain is treated as **legacy** and the operation is forwarded to the Virtualmin CLI through
   the `rustmin-vservers` sudo helper (`/usr/sbin/virtualmin …`), exactly as Virtualmin itself would run it.

The domain dropdown merges both worlds: native domains (from PostgreSQL) first, then Virtualmin's list
(cached for 300 s). The selected domain's details are always loaded for the domain actually shown in the
dropdown.

## What still uses the Virtualmin CLI

Only operations on **not-yet-migrated legacy domains**, for example:

- listing domains (`list-domains --name-only` and `--multiline` for detail info),
- reading DNS records, redirects, proxies, installed scripts, and PHP ini values,
- creating sub-servers/subdomains/aliases under a legacy parent, cloning, renaming, deleting,
- installing certificates and script installs (WordPress via the native installer is RustMin-owned once a
  domain is native),
- AWStats configuration discovery (configs in `/etc/awstats/awstats.<domain>.conf`). Report *generation*
  itself is pure AWStats (`/usr/lib/cgi-bin/awstats.pl`) driven by RustMin's `rustmin-awstats` helper; it
  only reads Virtualmin's config files and per-domain access logs.

Everything else — services, firewall, databases, users/groups, packages, storage, SSH, the webserver
converter — talks to the OS directly and never involves Virtualmin.

## Helper contracts worth knowing

- `rustmin-vservers` wraps the Virtualmin CLI with an allowlisted subcommand set and argument validation.
  Sudoers entries are per-verb (e.g. `virtualmin list-domains --name-only` is allowed; arbitrary Virtualmin
  commands are not).
- `rustmin-vsfiles` serves read-only file access for legacy web configs (e.g. the Nginx editor tab).
- Legacy writes are **not** validated/rolled back by RustMin — Virtualmin CLI errors surface in the
  operation's live log and in `/opt/rustmin/vservers/<op>.log`.

## Exiting coexistence: migration

Coexistence is a transition state, not a permanent requirement. The Migrasi tab adopts legacy domains into
native RustMin ownership in place (dry-run first, backup/rollback throughout) without touching Virtualmin's
data; afterwards the domain is managed natively by every operation above. See
[Migration from Virtualmin](MIGRATION.md) for the step-by-step guide, including what is preserved, rewritten,
and not (yet) carried over — notably alias domains, which the migrator currently reports as a blocker.

Once every domain is native and verified, Webmin/Virtualmin can be stopped and eventually uninstalled;
RustMin has no runtime dependency on it.
