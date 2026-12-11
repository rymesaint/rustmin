# Development

## Prerequisites

- Rust 1.99+ (edition 2024) with `rustfmt` and `clippy`
- Node.js `^22.18 || ^24.11 || >=26` and npm (frontend toolchain is Vite Plus; `npm run check` uses it)
- PostgreSQL 16/17 reachable via `DATABASE_URL` for the test suite

## Everyday commands

```sh
# Frontend
npm ci
npm run build          # production assets (public/build/)
npm run types:check    # vue-tsc --noEmit
npm run check          # lint + format check (oxlint/oxfmt via Vite Plus)
npm run check:fix      # auto-fix formatting/lint
npm run build:ssr      # optional: also build the SSR bundle

# Backend
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test             # unit + HTTP feature tests (needs a test database, see below)
./deploy/build-release.sh   # production release: incremental cleanup + CARGO_INCREMENTAL=0 + --locked
```

CI (`.github/workflows/ci.yml`) runs exactly: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`, then
`npm run types:check`, `npm run check`, `npm run build`.

## Running the panel locally

```sh
cp deploy/env/rustmin.env.example .env
# Edit .env: APP_KEY (./rustmin key:generate --show after a first build),
# APP_URL=http://127.0.0.1:8444, DATABASE_URL=postgres://…/rustmin_dev

cargo run              # panel on SERVER_HOST:SERVER_PORT (default 127.0.0.1:8444)
cargo run -- queue:work
```

For frontend development with HMR, `npm run dev` starts the server, queue worker, and Vite dev server
concurrently (see `package.json` scripts). Most panel pages require a reachable host environment — many
service calls degrade gracefully (empty results) when binaries or files are absent, which is exactly how the
test suite exercises them.

## Tests

- **Unit tests** live next to the code (`#[cfg(test)]` modules) for pure logic: parsers, validators, the
  webserver converter, cache helpers, migration helpers.
- **HTTP feature tests** live in `tests/welcome.rs` (and `tests/api.rs`). They boot the full application
  against a disposable PostgreSQL database. CI runs them with:

  ```sh
  DATABASE_URL=postgres://postgres:password@127.0.0.1:5432/laravel
  echo "APP_KEY=base64:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=" > .env.testing
  cargo test
  ```

  Never point `DATABASE_URL` for tests at a production database — feature tests create and delete rows and
  exercise helpers that touch the host.
- Host-dependent assertions (e.g. "page renders when a signed-in user exists") follow the existing gating
  pattern: check for the binary/file first (`Path::new("/usr/sbin/virtualmin").exists()`) and return early
  when absent, so the suite stays green on machines without Webmin/Virtualmin.
- Tests must not require root-only side effects on the developer machine beyond what CI provides; operations
  with real host effects (package upgrades, user creation) are exercised through the test client's HTTP calls
  only where they are safe/no-op in CI.

## Conventions

- **Handlers stay lean and resource-oriented** (`index/show/create/store/edit/update/destroy`). When an
  operation doesn't fit those verbs, add a focused sub-resource handler instead of custom verbs on an existing
  resource. See `AGENTS.md` for the full contributor/agent guide.
- **Services own host integration.** Parsing/validating input lives in handlers and `virtual_servers`
  validators; talking to the OS goes through `src/services/*` and the sudo helpers in `deploy/helpers/`.
  **Keep the two in sync:** if you change a helper's CLI contract, update both `deploy/helpers/rustmin-*`
  and its Rust caller. Helpers validate their arguments again — never trust the panel process alone.
- **Every write/delete UI action** needs an explicit confirmation step, an audit log line
  (`tracing::info!(actor = …, …)`), and — for long operations — detailed live progress over SSE with an
  unambiguous final `BERHASIL`/`[GAGAL]` line. Config writes must back up, validate with the real binary,
  and roll back on failure.
- **Password separation is intentional:** panel passwords (local accounts) and Linux system passwords are
  different credentials with different UI flows. Do not re-couple them.
- **Caches must invalidate on mutation.** Anything cached in the service layer (domain info/details, package
  lists) has a documented TTL and is invalidated by its mutating wrappers — follow that pattern for new caches.
- Commit style follows the existing history: `feat(scope): …`, `fix(scope): …`, `perf(scope): …`
  (e.g. `feat(vs): …`, `fix(packages): …`).

## Build cache

`.cargo/config.toml` redirects Cargo to a **shared build directory**
(`{cargo-cache-home}/build/laravel-rust`, i.e. `~/.cargo/build/laravel-rust` for the default cargo home) so
rebuilds across checkouts reuse dependency artifacts. The trade-off is growth: a working checkout accumulates
several GB of debug artifacts there (measured ~7 GB debug + ~2 GB release on a heavily used build machine,
dominated by `debug/incremental`).

Check before blaming the disk:

```sh
du -sh ~/.cargo/build ~/.cargo/registry
df -h /
```

Incremental compilation is disabled repo-wide (`[profile.dev] incremental = false` in `Cargo.toml`;
release builds already default to off, and CI also sets `CARGO_INCREMENTAL=0`). Cargo may still create
an empty skeleton `incremental` directory — that is harmless, and production builds delete it.

Production builds go through `deploy/build-release.sh`: it deletes the incremental dirs before and
after every build (also on failure), exports `CARGO_INCREMENTAL=0`, builds with `--locked`, uses `mold`
for linking when installed, and prints the elapsed time, binary size, and SHA-256. Dependency artifacts
in the shared build dir are kept, so rebuilds only recompile local crates. Measured on the production
server (6 cores): local-crate rebuild 2m31s with mold vs 3m26s with GNU ld, and the mold-linked binary
is 49 MB vs 72 MB because mold emits no `.symtab` (stripped; panic backtraces lose function names — set
`RUSTFLAGS="-C link-arg=-fuse-ld=bfd"` for the script to keep GNU ld symbols instead).

Safe periodic cleanup — incremental data only (rebuilds local crates without incremental history; dependencies
are unaffected):

```sh
rm -rf ~/.cargo/build/laravel-rust/debug/incremental \
       ~/.cargo/build/laravel-rust/release/incremental \
       target/debug/incremental target/release/incremental
```

Stale fingerprint units accumulate the same way in the new build-dir layout
(`{build-dir}/<profile>/build/<crate>/<hash>/out`, one tree per past build configuration). If the shared
dir grows again, prune the local crate's stale units — keep the newest unit per artifact group — and
delete whole trees left by package names that are no longer in `Cargo.toml` (e.g. the old `server-panel`
name). On 2026-12-11 this reclaimed 2.3 GB on the production server (9.0 GB → 6.8 GB) with the newest
unit of every group kept, so the next build of the current configuration stays cached.

`cargo clean` in a checkout reclaims everything for that build directory but forces a full dependency rebuild
(minutes) the next time — reserve it for when space is actually tight.

## Project layout

See [Architecture](ARCHITECTURE.md#repository-layout) for the full map of `src/`, `resources/js/`, `deploy/`,
and `tests/`.
