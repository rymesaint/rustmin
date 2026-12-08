# Benchmarks

Measured numbers behind the performance notes in [Architecture](ARCHITECTURE.md#performance-notes).
All measurements were taken on a representative production-class server (Intel Xeon E5-2680 v4,
~6 GB RAM, Ubuntu 22.04, NVMe/SATA SSD) with both panels **idle** (no user sessions active), against
loopback endpoints unless noted otherwise. Numbers will vary with hardware and load — treat the
*magnitudes and ratios* as the result, not the exact milliseconds.

## Panel comparison: RustMin vs Webmin/Virtualmin

Methodology: 10 hits each, alternating between panels, `curl -skL` (login pages, unauthenticated),
median/min/max reported. Memory is systemd cgroup `MemoryCurrent` sampled while idle.

| Metric | RustMin | Webmin / Virtualmin | Notes |
|---|---|---|---|
| Login page, total time (median) | **148 ms** (108–184 ms) | 865 ms (672–1157 ms) | RustMin measured through its production path (HTTPS reverse proxy → panel); Webmin direct to its port |
| Login page, TTFB (median) | **148 ms** | 777 ms | Loopback server-side generation dominates both |
| Login HTML size | 1.9 KB (compressed shell) + JS/CSS assets below | 27 KB | |
| Frontend payload (first visit) | ~0.84 MB JS (~0.20 MB gzip) + ~63 KB CSS, cached by the browser afterwards | included in the 27 KB page + theme assets | RustMin is an SPA: first load downloads more, subsequent navigations are JSON only |
| Service memory (cgroup, idle) | ~108 MiB total (main ~81 MiB + queue worker ~27 MiB) | ~179 MiB | `systemctl show -p MemoryCurrent` |
| Main process RSS (idle) | ~70 MB (main) + ~49 MB (queue) | ~10 MB (miniserv parent) | Webmin forks a new Perl process per request, which is where its latency comes from (next row) |
| CPU while idle (10 s sample) | ~0.1% of one core per process | ~0% | Both are effectively free at idle |

**Reading the result:** the login response itself is ~5× faster on RustMin (148 ms vs 865 ms median),
and the two services together use less memory than Webmin's cgroup. The trade-off is first-visit payload:
RustMin ships a ~200 KB (gzip) JS bundle that the browser caches, while Webmin renders each page
server-side (~27 KB HTML) but pays ~0.8 s of Perl/Webmin-core loading per request.

Caveats:

- Only **unauthenticated login pages** were measured (no shared test credentials on the production
  instance). Authenticated page timings depend on the operation (see component timings below) and on
  cache state.
- RustMin was measured through its HTTPS reverse proxy, which makes its numbers conservative;
  a direct loopback hit with the correct `Host` header answered in ~50 ms (single sample).
- Webmin was measured direct-to-port with a self-signed certificate (loopback TLS excluded from the
  comparison by using loopback for both).

## Component timings

These are the building blocks behind the panel-level numbers, measured with shell loops on the same
server. They explain where time went before the optimizations referenced in
[Architecture — Performance notes](ARCHITECTURE.md#performance-notes), and what remains inherently
expensive.

| Operation | Before | After | Mechanism |
|---|---|---|---|
| `systemctl is-active` for 26 service units (dashboard) | 744 ms (26 sequential `sudo` calls) | **41 ms** (1 multi-unit call) | `service_control::statuses()` |
| `apt list --upgradable` (cold) | 1252 ms, fetched **twice concurrently** by the dashboard on cache miss | 1252 ms once, then 1800 s cache | Dashboard derives the summary from the single fetched list |
| Software-version probes (10 commands) | sequential spawns | parallel (`tokio::join!`), then 3600 s cache | `fetch_versions()` |
| CPU usage sample (`/metrics`, dashboard) | fixed 200 ms `sleep` per call | delta between polls (3 s apart), no sleep | Jiffy delta in `system::metrics` |
| Virtualmin CLI, one domain detail call (DNS, SSL, redirects, proxies, scripts, PHP ini) | ~0.9–1.4 s **each**, all fetched on every page load | fetched **lazily per tab**, then cached 300 s | `/virtualservers/{ssl,dns,apps,web}-data` endpoints |
| Virtualmin CLI, domain info (`list-domains --multiline --domain`) | ~2.5–3.5 s | same call, but cached 300 s and warmed in the background for all domains after first load | Info cache + one-time warmup |
| Virtualmin CLI, domain list (`list-domains --name-only`) | ~1.35 s | cached 300 s | `virtualmin::domains()` |

User-observed end-to-end effects that motivated these changes:

- Virtual Servers page load: ~1700 ms → warm loads are served from the caches above (order of
  100–300 ms of server time); per-tab data loads on first tab open (~1 s for the one/few CLI calls
  that tab needs, then cached).
- Switching the selected virtual server: ~4000 ms cold (info call + all detail calls) → info warmup
  makes repeat switches cache hits.
- Dashboard load: ~3500 ms → the 744 ms service-status loop, the duplicate apt fetch, sequential
  version probes, and the 200 ms CPU sleep were the removable parts; what remains is mostly
  `ps`/`ip`/`df`/`last` reads plus cache hits.

## Reproducing

```sh
# Panel login responses (10 hits each; adjust ports to your install)
for i in $(seq 1 10); do
  curl -skL -o /dev/null -w "rustmin  total=%{time_total}s ttfb=%{time_starttransfer}s size=%{size_download}\n" \
    https://panel.example.com/login
  curl -skL -o /dev/null -w "webmin   total=%{time_total}s ttfb=%{time_starttransfer}s size=%{size_download}\n" \
    https://127.0.0.1:8443/
done

# Service status: sequential vs single multi-unit call
time (for s in nginx mariadb postgresql postfix dovecot ssh cron; do sudo systemctl is-active $s >/dev/null; done)
time sudo systemctl is-active nginx mariadb postgresql postfix dovecot ssh cron

# Memory footprint
systemctl show rustmin rustmin-queue webmin -p Id,MemoryCurrent,MainPID
```

Authenticated-page timings require a test account on your own instance; the component table above is
the reliable predictor for those (sum the rows your page actually triggers, minus cache hits).
