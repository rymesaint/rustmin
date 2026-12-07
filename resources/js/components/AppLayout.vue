<script setup lang="ts">
import { Link, router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, ref, watch } from 'vue';

const props = defineProps<{
    user: string;
    hostname: string;
    title: string;
    subtitle?: string;
}>();

const page = usePage();
const currentPath = computed(() => page.url.split('?')[0]);

interface MenuItem {
    label: string;
    href: string;
}

interface MenuGroup {
    id: string;
    label: string;
    items: MenuItem[];
}

const menuGroups: MenuGroup[] = [
    {
        id: 'utama',
        label: 'Utama',
        items: [
            { label: 'Dashboard', href: '/' },
            { label: 'Domain', href: '/domains' },
            { label: 'Virtual Servers', href: '/virtualservers' },
        ],
    },
    {
        id: 'sistem',
        label: 'Sistem',
        items: [
            { label: 'Layanan', href: '/services' },
            { label: 'Proses', href: '/processes' },
            { label: 'System & Server Status', href: '/status' },
            { label: 'System Log', href: '/logs' },
            { label: 'Rotasi Log', href: '/logrotate' },
            { label: 'Hardware Information', href: '/hardware' },
            { label: 'System Time', href: '/time' },
            { label: 'GRUB2 Boot Loader', href: '/grub' },
            { label: 'Terminal', href: '/terminal' },
        ],
    },
    {
        id: 'server',
        label: 'Server',
        items: [
            { label: 'Server Modules', href: '/servers' },
            { label: 'SSH Server', href: '/ssh' },
            { label: 'PHP Configuration', href: '/php' },
            { label: 'Perl Modules', href: '/perl' },
            { label: 'Ruby Gems', href: '/ruby' },
            { label: 'Printer Administration', href: '/printers' },
            { label: 'NIS Client and Server', href: '/nis' },
            { label: 'AWStats', href: '/awstats' },
        ],
    },
    {
        id: 'jaringan',
        label: 'Jaringan & Keamanan',
        items: [
            { label: 'Network Configuration', href: '/network' },
            { label: 'Bandwidth Monitoring', href: '/bandwidth' },
            { label: 'Firewalld', href: '/firewalld' },
            { label: 'Linux Firewall', href: '/firewall' },
            { label: 'Fail2Ban', href: '/fail2ban' },
            { label: 'TCP Wrappers', href: '/wrappers' },
        ],
    },
    {
        id: 'penyimpanan',
        label: 'Penyimpanan',
        items: [
            { label: 'File System', href: '/filesystems' },
            { label: 'Linux RAID', href: '/raid' },
            { label: 'Logical Volume Management', href: '/lvm' },
            { label: 'Partition on Local Disks', href: '/partitions' },
            { label: 'Kuota Disk', href: '/quotas' },
        ],
    },
    {
        id: 'filetransfer',
        label: 'File & Transfer',
        items: [
            { label: 'File Manager', href: '/files' },
            { label: 'Upload & Download', href: '/transfer' },
        ],
    },
    {
        id: 'akun',
        label: 'Akun & Keamanan',
        items: [
            { label: 'Pengguna & Grup', href: '/users' },
            { label: 'Ganti Password', href: '/account/password' },
        ],
    },
    {
        id: 'paket',
        label: 'Paket & Backup',
        items: [
            { label: 'Paket', href: '/packages' },
            { label: 'Backup File', href: '/backups' },
        ],
    },
    {
        id: 'database',
        label: 'MySQL/MariaDB',
        items: [
            { label: 'Databases', href: '/mysql' },
            { label: 'Pengguna & Izin', href: '/mysql/users' },
            { label: 'Binary Log', href: '/mysql/binlog' },
            { label: 'Koneksi', href: '/mysql/connection' },
            { label: 'SSL', href: '/mysql/ssl' },
            { label: 'Password Admin', href: '/mysql/admin-password' },
        ],
    },
    {
        id: 'postgresql',
        label: 'PostgreSQL',
        items: [
            { label: 'Databases', href: '/postgres' },
            { label: 'Pengguna & Izin', href: '/postgres/users' },
            { label: 'WAL / Binary Log', href: '/postgres/wal' },
            { label: 'Koneksi', href: '/postgres/connection' },
            { label: 'SSL', href: '/postgres/ssl' },
            { label: 'Allowed Hosts', href: '/postgres/pg-hba' },
            { label: 'Password Admin', href: '/postgres/admin-password' },
        ],
    },
    {
        id: 'penjadwalan',
        label: 'Penjadwalan',
        items: [{ label: 'Cron Jobs', href: '/cron' }],
    },
    {
        id: 'konfigurasi',
        label: 'Konfigurasi',
        items: [{ label: 'Pengaturan', href: '/settings' }],
    },
];

const menuSearch = ref('');

const storedOpenGroups = (() => {
    try {
        return JSON.parse(localStorage.getItem('sidebar-open-groups') ?? '{}') as Record<string, boolean>;
    } catch {
        return {} as Record<string, boolean>;
    }
})();

const openGroups = ref<Record<string, boolean>>(storedOpenGroups);

const visibleGroups = computed(() => {
    const query = menuSearch.value.trim().toLowerCase();

    if (!query) {
        return menuGroups;
    }

    return menuGroups
        .map((group) => ({
            ...group,
            items: group.items.filter(
                (item) => item.label.toLowerCase().includes(query) || item.href.toLowerCase().includes(query),
            ),
        }))
        .filter((group) => group.items.length > 0);
});

interface Crumb {
    label: string;
    href?: string;
}

const MODULE_LABELS: Record<string, string> = {
    apache: 'Apache Web Server',
    nginx: 'Nginx Webserver',
    bind: 'BIND DNS Server',
    dovecot: 'Dovecot IMAP/POP3 Server',
    mariadb: 'MariaDB Database Server',
    postgresql: 'PostgreSQL Database Server',
    caddy: 'Caddy Web Server',
    postfix: 'Postfix Mail Server',
    procmail: 'Procmail Mail Filter',
    proftpd: 'ProFTPD Server',
    spamassassin: 'SpamAssassin Mail Filter',
    ssh: 'SSH Server',
};

const breadcrumbs = computed<Crumb[]>(() => {
    const path = currentPath.value;
    const query = new URLSearchParams(page.url.split('?')[1] ?? '');
    const db = query.get('db') ?? '';
    const table = query.get('table') ?? '';

    const dbTrail = (root: string, base: string): Crumb[] => {
        if (path === base || path === `${base}/databases`) {
            return [{ label: root, href: base }, { label: 'Databases' }];
        }
        if (path === `${base}/tables`) {
            return [
                { label: root, href: base },
                { label: 'Databases', href: base },
                { label: db ? `Tabel · ${db}` : 'Tabel' },
            ];
        }
        if (path === `${base}/data`) {
            return [
                { label: root, href: base },
                { label: 'Databases', href: base },
                {
                    label: db ? `Tabel · ${db}` : 'Tabel',
                    href: db ? `${base}/tables?db=${encodeURIComponent(db)}` : undefined,
                },
                { label: table ? `Data · ${table}` : 'Data Tabel' },
            ];
        }
        if (path === `${base}/users`) {
            return [{ label: root, href: base }, { label: 'Pengguna & Izin' }];
        }
        if (path === `${base}/grants`) {
            return [
                { label: root, href: base },
                { label: 'Pengguna & Izin', href: `${base}/users` },
                { label: 'Grant Editor' },
            ];
        }
        if (path === `${base}/binlog`) {
            return [{ label: root, href: base }, { label: 'Binary Log' }];
        }
        if (path === `${base}/wal`) {
            return [{ label: root, href: base }, { label: 'WAL / Binary Log' }];
        }
        if (path === `${base}/connection`) {
            return [{ label: root, href: base }, { label: 'Koneksi' }];
        }
        if (path === `${base}/ssl`) {
            return [{ label: root, href: base }, { label: 'SSL' }];
        }
        if (path === `${base}/admin-password`) {
            return [{ label: root, href: base }, { label: 'Password Admin' }];
        }
        return [{ label: root, href: base }];
    };

    if (path === '/mysql' || path.startsWith('/mysql/')) {
        return dbTrail('MySQL/MariaDB', '/mysql');
    }

    if (path === '/postgres' || path.startsWith('/postgres/')) {
        return dbTrail('PostgreSQL', '/postgres');
    }

    const segments = path.split('/').filter(Boolean);

    if (segments[0] === 'servers') {
        if (segments.length === 1) {
            return [{ label: 'Server' }, { label: 'Server Modules' }];
        }

        const id = segments[1] ?? '';
        return [{ label: 'Server' }, { label: 'Server Modules', href: '/servers' }, { label: MODULE_LABELS[id] ?? id }];
    }

    const trails: Record<string, Crumb[]> = {
        '/': [{ label: 'Utama' }, { label: 'Dashboard' }],
        '/domains': [{ label: 'Utama' }, { label: 'Domain' }],
        '/services': [{ label: 'Sistem' }, { label: 'Layanan' }],
        '/processes': [{ label: 'Sistem' }, { label: 'Proses' }],
        '/logs': [{ label: 'Sistem' }, { label: 'System Log' }],
        '/logrotate': [{ label: 'Sistem' }, { label: 'Rotasi Log' }],
        '/filesystems': [{ label: 'Penyimpanan' }, { label: 'File System' }],
        '/awstats': [{ label: 'Server', href: '/servers' }, { label: 'AWStats' }],
        '/ssh': [{ label: 'Server', href: '/servers' }, { label: 'SSH Server' }],
        '/files': [{ label: 'File & Transfer', href: '/files' }, { label: 'File Manager' }],
        '/transfer': [{ label: 'File & Transfer' }, { label: 'Upload & Download' }],
        '/status': [{ label: 'Sistem' }, { label: 'System & Server Status' }],
        '/terminal': [{ label: 'Sistem' }, { label: 'Terminal' }],
        '/php': [{ label: 'Server' }, { label: 'PHP Configuration' }],
        '/perl': [{ label: 'Server' }, { label: 'Perl Modules' }],
        '/ruby': [{ label: 'Server' }, { label: 'Ruby Gems' }],
        '/bandwidth': [{ label: 'Jaringan & Keamanan' }, { label: 'Bandwidth Monitoring' }],
        '/fail2ban': [{ label: 'Jaringan & Keamanan' }, { label: 'Fail2Ban' }],
        '/firewalld': [{ label: 'Jaringan & Keamanan' }, { label: 'Firewalld' }],
        '/firewall': [{ label: 'Jaringan & Keamanan' }, { label: 'Linux Firewall' }],
        '/network': [{ label: 'Jaringan & Keamanan' }, { label: 'Network Configuration' }],
        '/nis': [{ label: 'Server' }, { label: 'NIS Client and Server' }],
        '/wrappers': [{ label: 'Jaringan & Keamanan' }, { label: 'TCP Wrappers' }],
        '/grub': [{ label: 'Sistem' }, { label: 'GRUB2 Boot Loader' }],
        '/hardware': [{ label: 'Sistem' }, { label: 'Hardware Information' }],
        '/raid': [{ label: 'Penyimpanan' }, { label: 'Linux RAID' }],
        '/lvm': [{ label: 'Penyimpanan' }, { label: 'Logical Volume Management' }],
        '/partitions': [{ label: 'Penyimpanan' }, { label: 'Partition on Local Disks' }],
        '/printers': [{ label: 'Server' }, { label: 'Printer Administration' }],
        '/time': [{ label: 'Sistem' }, { label: 'System Time' }],
        '/virtualservers': [{ label: 'Utama' }, { label: 'Virtual Servers' }],
        '/users': [{ label: 'Akun & Keamanan' }, { label: 'Pengguna & Grup' }],
        '/account/password': [{ label: 'Akun & Keamanan', href: '/users' }, { label: 'Ganti Password' }],
        '/packages': [{ label: 'Paket & Backup' }, { label: 'Paket' }],
        '/backups': [{ label: 'Paket & Backup' }, { label: 'Backup File' }],
        '/quotas': [{ label: 'Penyimpanan' }, { label: 'Kuota Disk' }],
        '/cron': [{ label: 'Penjadwalan' }, { label: 'Cron Jobs' }],
        '/settings': [{ label: 'Konfigurasi' }, { label: 'Pengaturan' }],
    };

    return trails[path] ?? [{ label: 'Dashboard' }];
});

function isActive(href: string): boolean {
    return currentPath.value === href;
}

function groupHasActive(group: MenuGroup): boolean {
    return group.items.some((item) => isActive(item.href));
}

function isGroupOpen(group: MenuGroup): boolean {
    if (menuSearch.value.trim()) {
        return true;
    }

    if (group.id in openGroups.value) {
        return openGroups.value[group.id] ?? false;
    }

    return groupHasActive(group) || group.id === menuGroups[0]?.id;
}

function toggleGroup(group: MenuGroup) {
    const next = !isGroupOpen(group);
    openGroups.value = { ...openGroups.value, [group.id]: next };

    try {
        localStorage.setItem('sidebar-open-groups', JSON.stringify(openGroups.value));
    } catch {
        // Storage may be unavailable (private mode); the toggle still applies for this session.
    }
}

interface Toast {
    id: number;
    kind: 'success' | 'error';
    message: string;
}

const toasts = ref<Toast[]>([]);
let toastSeq = 0;

function pushToast(kind: Toast['kind'], message: string) {
    const id = ++toastSeq;
    toasts.value.push({ id, kind, message });
    setTimeout(() => dismissToast(id), kind === 'success' ? 6000 : 10000);
}

function dismissToast(id: number) {
    toasts.value = toasts.value.filter((toast) => toast.id !== id);
}

watch(
    () => page.props.status,
    (value) => {
        if (typeof value === 'string' && value.trim()) {
            pushToast('success', value);
        }
    },
);

watch(
    () => page.props.errors,
    (value) => {
        if (value && typeof value === 'object') {
            for (const message of Object.values(value as Record<string, string>)) {
                if (typeof message === 'string' && message.trim()) {
                    pushToast('error', message);
                }
            }
        }
    },
    { deep: true },
);

const menuNav = ref<HTMLElement | null>(null);
const MENU_SCROLL_KEY = 'sidebar-scroll-top';

function saveSidebarScroll() {
    if (menuNav.value) {
        try {
            sessionStorage.setItem(MENU_SCROLL_KEY, String(menuNav.value.scrollTop));
        } catch {
            // Storage may be unavailable; scrolling still works for this session.
        }
    }
}

onMounted(() => {
    nextTick(() => {
        if (!menuNav.value) {
            return;
        }

        try {
            const stored = Number(sessionStorage.getItem(MENU_SCROLL_KEY) ?? 0);
            if (stored > 0) {
                menuNav.value.scrollTop = stored;
            }
        } catch {
            // Ignore unavailable storage.
        }
    });
});

function logout() {
    router.post('/logout');
}
</script>

<template>
    <div class="relative min-h-screen overflow-hidden bg-[#060913] text-white">
        <div
            class="pointer-events-none fixed -left-40 -top-40 h-[28rem] w-[28rem] rounded-full bg-indigo-500/25 blur-3xl"
        />
        <div
            class="pointer-events-none fixed -bottom-48 -right-32 h-[30rem] w-[30rem] rounded-full bg-fuchsia-500/15 blur-3xl"
        />
        <div class="pointer-events-none fixed left-1/3 top-1/2 h-72 w-72 rounded-full bg-cyan-400/10 blur-3xl" />

        <div class="relative z-10 flex min-h-screen">
            <aside
                class="fixed inset-y-0 left-0 z-30 hidden w-72 shrink-0 flex-col border-r border-white/10 bg-[#0a0e1a]/80 p-5 backdrop-blur-2xl lg:flex"
            >
                <div class="flex items-center gap-3 px-2">
                    <div
                        class="flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-500 via-violet-500 to-fuchsia-500 text-base font-bold shadow-lg shadow-indigo-500/25"
                    >
                        R
                    </div>
                    <div>
                        <p class="text-sm font-semibold leading-tight">RustMin</p>
                        <p class="text-xs text-white/40">Server Panel</p>
                    </div>
                </div>

                <div class="relative mt-6">
                    <svg
                        class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-white/35"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        aria-hidden="true"
                    >
                        <circle cx="11" cy="11" r="7" />
                        <path d="m20 20-3.5-3.5" />
                    </svg>
                    <input v-model="menuSearch" type="search" placeholder="Cari menu…" class="glass-input pl-9" />
                    <button
                        v-if="menuSearch"
                        type="button"
                        class="absolute right-2 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-md text-white/40 transition hover:bg-white/10 hover:text-white"
                        aria-label="Bersihkan pencarian menu"
                        @click="menuSearch = ''"
                    >
                        <svg
                            class="h-3.5 w-3.5"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2.5"
                            stroke-linecap="round"
                            aria-hidden="true"
                        >
                            <path d="M18 6 6 18M6 6l12 12" />
                        </svg>
                    </button>
                </div>

                <nav
                    ref="menuNav"
                    class="glass-scroll mt-5 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-1"
                    @scroll="saveSidebarScroll"
                >
                    <div v-for="group in visibleGroups" :key="group.id">
                        <button
                            type="button"
                            class="flex w-full items-center justify-between rounded-lg px-2 py-1.5 text-left transition hover:bg-white/5"
                            :aria-expanded="isGroupOpen(group)"
                            @click="toggleGroup(group)"
                        >
                            <span
                                class="text-[11px] font-semibold uppercase tracking-[0.18em]"
                                :class="groupHasActive(group) ? 'text-white/80' : 'text-white/40'"
                            >
                                {{ group.label }}
                            </span>
                            <svg
                                class="h-3.5 w-3.5 shrink-0 text-white/35 transition-transform duration-200"
                                :class="isGroupOpen(group) ? 'rotate-180' : ''"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2.5"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                aria-hidden="true"
                            >
                                <path d="m6 9 6 6 6-6" />
                            </svg>
                        </button>

                        <div v-if="isGroupOpen(group)" class="mt-1.5 flex flex-col gap-1">
                            <Link
                                v-for="item in group.items"
                                :key="item.href"
                                :href="item.href"
                                class="ml-2 flex items-center gap-3 rounded-xl border-l px-3 py-2.5 text-sm transition"
                                :class="
                                    isActive(item.href)
                                        ? 'border-indigo-400/40 bg-gradient-to-r from-white/10 to-white/[0.03] text-white shadow-lg shadow-black/20'
                                        : 'border-white/10 text-white/50 hover:border-white/20 hover:bg-white/5 hover:text-white/80'
                                "
                            >
                                <span
                                    class="h-1.5 w-1.5 shrink-0 rounded-full"
                                    :class="
                                        isActive(item.href)
                                            ? 'bg-gradient-to-r from-indigo-400 to-fuchsia-400'
                                            : 'bg-white/20'
                                    "
                                />
                                <span class="truncate">{{ item.label }}</span>
                            </Link>
                        </div>
                    </div>

                    <p v-if="visibleGroups.length === 0" class="px-2 text-xs text-white/30">
                        Tidak ada menu yang cocok.
                    </p>
                </nav>

                <div class="mt-4 shrink-0 rounded-2xl border border-white/10 bg-white/[0.04] p-4">
                    <div class="flex items-center gap-3">
                        <div
                            class="flex h-9 w-9 items-center justify-center rounded-full bg-gradient-to-br from-indigo-500 to-fuchsia-500 text-sm font-semibold uppercase"
                        >
                            {{ props.user.slice(0, 1) || 'A' }}
                        </div>
                        <div class="min-w-0">
                            <p class="truncate text-sm font-medium">{{ props.user || 'admin' }}</p>
                            <p class="text-xs text-white/40">Administrator</p>
                        </div>
                    </div>
                    <Link
                        href="/account/password"
                        class="mt-4 block w-full rounded-lg border border-white/10 px-3 py-2 text-center text-xs text-white/60 transition hover:border-white/20 hover:text-white"
                    >
                        Ganti password
                    </Link>
                    <button
                        type="button"
                        class="mt-2 w-full rounded-lg border border-white/10 px-3 py-2 text-xs text-white/60 transition hover:border-white/20 hover:text-white"
                        @click="logout"
                    >
                        Keluar
                    </button>
                </div>
            </aside>

            <div class="flex min-w-0 flex-1 flex-col lg:pl-72">
                <header
                    class="sticky top-0 z-20 flex items-center justify-between gap-4 border-b border-white/10 bg-[#060913]/60 px-5 py-4 backdrop-blur-xl sm:px-8"
                >
                    <div class="min-w-0">
                        <p class="text-xs uppercase tracking-[0.25em] text-white/35">{{ subtitle ?? 'Overview' }}</p>
                        <h1 class="truncate text-lg font-semibold sm:text-xl">{{ title }}</h1>
                    </div>

                    <div class="flex items-center gap-3">
                        <span
                            class="hidden items-center gap-2 rounded-full border border-emerald-400/20 bg-emerald-400/10 px-3 py-1.5 text-xs text-emerald-300 sm:flex"
                        >
                            <span class="relative flex h-2 w-2">
                                <span
                                    class="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-60"
                                />
                                <span class="relative inline-flex h-2 w-2 rounded-full bg-emerald-400" />
                            </span>
                            Online
                        </span>
                        <span class="hidden text-sm text-white/40 md:block">{{ hostname }}</span>
                        <button
                            type="button"
                            class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white lg:hidden"
                            @click="logout"
                        >
                            Keluar
                        </button>
                    </div>
                </header>

                <main class="flex-1 space-y-5 px-5 py-6 sm:px-8">
                    <nav
                        v-if="breadcrumbs.length > 1"
                        aria-label="Breadcrumb"
                        class="flex flex-wrap items-center gap-1.5 text-xs"
                    >
                        <template v-for="(crumb, index) in breadcrumbs" :key="index">
                            <svg
                                v-if="index > 0"
                                class="h-3.5 w-3.5 shrink-0 text-white/25"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2.5"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                aria-hidden="true"
                            >
                                <path d="m9 6 6 6-6 6" />
                            </svg>
                            <Link
                                v-if="crumb.href && index < breadcrumbs.length - 1"
                                :href="crumb.href"
                                class="text-white/40 transition hover:text-white/75"
                            >
                                {{ crumb.label }}
                            </Link>
                            <span v-else class="font-medium text-white/85" aria-current="page">{{ crumb.label }}</span>
                        </template>
                    </nav>
                    <slot />
                </main>
            </div>
        </div>

        <div
            class="pointer-events-none fixed right-4 top-4 z-[60] flex w-[min(92vw,380px)] flex-col gap-2 sm:right-6 sm:top-6"
        >
            <div
                v-for="toast in toasts"
                :key="toast.id"
                class="toast-item pointer-events-auto flex items-start gap-3 rounded-2xl border bg-[#0d1222]/90 p-4 shadow-2xl shadow-black/50 backdrop-blur-2xl"
                :class="toast.kind === 'success' ? 'border-emerald-400/30' : 'border-rose-400/30'"
            >
                <svg
                    v-if="toast.kind === 'success'"
                    class="mt-0.5 h-5 w-5 shrink-0 text-emerald-300"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                >
                    <circle cx="12" cy="12" r="9" />
                    <path d="m8.5 12.5 2.5 2.5 4.5-5" />
                </svg>
                <svg
                    v-else
                    class="mt-0.5 h-5 w-5 shrink-0 text-rose-300"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                >
                    <path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
                    <path d="M12 9v4M12 17h.01" />
                </svg>
                <p class="min-w-0 flex-1 text-sm leading-relaxed text-white/85">{{ toast.message }}</p>
                <button
                    type="button"
                    class="-mr-1 -mt-1 flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-white/40 transition hover:bg-white/10 hover:text-white"
                    aria-label="Tutup notifikasi"
                    @click="dismissToast(toast.id)"
                >
                    <svg
                        class="h-3.5 w-3.5"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.5"
                        stroke-linecap="round"
                        aria-hidden="true"
                    >
                        <path d="M18 6 6 18M6 6l12 12" />
                    </svg>
                </button>
            </div>
        </div>
    </div>
</template>
