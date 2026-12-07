<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface NetworkInterface {
    name: string;
    state: string;
    mac: string;
    addresses: string[];
}

interface Route {
    destination: string;
    via: string;
    dev: string;
    proto: string;
    metric: string;
    raw: string;
}

interface Props {
    user: string;
    hostname: string;
    interfaces: NetworkInterface[];
    routes: Route[];
    currentHostname: string;
    nameservers: string[];
    resolvConf: string;
    hostsContent: string;
    netplanContent: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

type NetTab = 'interfaces' | 'routing' | 'hostname' | 'hosts';

const TABS: { id: NetTab; label: string }[] = [
    { id: 'interfaces', label: 'Network Interfaces' },
    { id: 'routing', label: 'Routing and Gateways' },
    { id: 'hostname', label: 'Hostname and DNS Client' },
    { id: 'hosts', label: 'Host Addresses' },
];

const activeTab = ref<NetTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('network-active-tab') as NetTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'interfaces';
        } catch {
            return 'interfaces';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('network-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

// Interfaces

const ifaceTarget = ref<{ iface: NetworkInterface; up: boolean } | null>(null);

function submitIface() {
    if (!ifaceTarget.value) return;
    router.post(
        ifaceTarget.value.up ? '/network/iface-up' : '/network/iface-down',
        { iface: ifaceTarget.value.iface.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                ifaceTarget.value = null;
            },
        },
    );
}

// Routing

const routeDest = ref('');
const routeVia = ref('');
const routeDev = ref('');
const routeMetric = ref('');
const confirmRouteAdd = ref(false);
const routeDeleteTarget = ref<Route | null>(null);

function submitRouteAdd() {
    router.post(
        '/network/route-add',
        {
            destination: routeDest.value.trim(),
            via: routeVia.value.trim(),
            dev: routeDev.value,
            metric: routeMetric.value.trim(),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmRouteAdd.value = false;
                routeDest.value = '';
                routeVia.value = '';
                routeMetric.value = '';
            },
        },
    );
}

function submitRouteDelete() {
    if (!routeDeleteTarget.value) return;
    const route = routeDeleteTarget.value;
    router.post(
        '/network/route-del',
        { destination: route.destination, via: route.via, dev: route.dev, metric: route.metric },
        {
            preserveScroll: true,
            onSuccess: () => {
                routeDeleteTarget.value = null;
            },
        },
    );
}

// Hostname & DNS

const hostnameInput = ref(props.currentHostname);
const confirmHostname = ref(false);
const nameservers = ref<string[]>([...props.nameservers]);
const newNameserver = ref('');
const confirmDns = ref(false);
const resolvRaw = ref(props.resolvConf);
const confirmDnsRaw = ref(false);

watch(
    () => props.resolvConf,
    (value) => {
        resolvRaw.value = value;
    },
);

function addNameserver() {
    const ip = newNameserver.value.trim();
    if (ip && !nameservers.value.includes(ip)) {
        nameservers.value.push(ip);
    }
    newNameserver.value = '';
}

function submitHostname() {
    router.post(
        '/network/hostname',
        { hostname: hostnameInput.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmHostname.value = false;
            },
        },
    );
}

function submitDns() {
    router.post(
        '/network/dns',
        { nameservers: [...nameservers.value] },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmDns.value = false;
            },
        },
    );
}

function submitDnsRaw() {
    router.post(
        '/network/dns-raw',
        { content: resolvRaw.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmDnsRaw.value = false;
            },
        },
    );
}

// Host addresses

const hostsRaw = ref(props.hostsContent);
const confirmHosts = ref(false);

watch(
    () => props.hostsContent,
    (value) => {
        hostsRaw.value = value;
    },
);

function submitHosts() {
    router.post(
        '/network/hosts',
        { content: hostsRaw.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmHosts.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="Network Configuration" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Network Configuration" subtitle="Sistem">
        <div
            class="glass-scroll flex gap-1 overflow-x-auto rounded-2xl border border-white/10 bg-white/[0.04] p-1.5 backdrop-blur-2xl"
        >
            <button
                v-for="tab in TABS"
                :key="tab.id"
                type="button"
                class="shrink-0 rounded-xl px-3.5 py-2 text-xs font-medium transition"
                :class="
                    activeTab === tab.id
                        ? 'bg-gradient-to-r from-white/15 to-white/[0.05] text-white shadow-lg shadow-black/20'
                        : 'text-white/50 hover:bg-white/5 hover:text-white/80'
                "
                @click="activeTab = tab.id"
            >
                {{ tab.label }}
            </button>
        </div>

        <template v-if="activeTab === 'interfaces'">
            <GlassCard title="Network Interfaces">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[760px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Antarmuka</th>
                                <th class="px-2 py-2 font-medium">Status</th>
                                <th class="px-2 py-2 font-medium">Alamat</th>
                                <th class="px-2 py-2 font-medium">MAC</th>
                                <th class="px-2 py-2 text-right font-medium">Aksi</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="iface in interfaces" :key="iface.name" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-white/80">{{ iface.name }}</td>
                                <td class="px-2 py-2.5">
                                    <span
                                        :class="
                                            iface.state.toUpperCase() === 'UP' ? 'text-emerald-300' : 'text-white/40'
                                        "
                                        >{{ iface.state }}</span
                                    >
                                </td>
                                <td class="px-2 py-2.5 text-white/60">{{ iface.addresses.join(' · ') || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/45">{{ iface.mac || '—' }}</td>
                                <td class="px-2 py-2.5">
                                    <div class="flex justify-end gap-1.5">
                                        <button
                                            type="button"
                                            class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                                            @click="ifaceTarget = { iface, up: true }"
                                        >
                                            Aktifkan
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                            @click="ifaceTarget = { iface, up: false }"
                                        >
                                            Nonaktifkan
                                        </button>
                                    </div>
                                </td>
                            </tr>
                            <tr v-if="interfaces.length === 0">
                                <td colspan="5" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada antarmuka terdeteksi.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
                <p v-if="errors.iface" class="mt-3 text-xs text-rose-300">{{ errors.iface }}</p>
                <p class="mt-4 text-xs leading-relaxed text-white/40">
                    Menonaktifkan antarmuka pemilik rute default ditolak helper. Konfigurasi alamat persisten dikelola
                    Netplan (lihat di bawah) — halaman ini hanya status dan up/down runtime.
                </p>
            </GlassCard>

            <GlassCard title="Konfigurasi Netplan (hanya baca)">
                <textarea
                    :value="netplanContent || '(tidak ada file netplan)'"
                    rows="16"
                    readonly
                    spellcheck="false"
                    class="glass-editor resize-y"
                />
                <p class="mt-3 text-xs leading-relaxed text-white/35">
                    File Netplan di server ini dihasilkan cloud-init — perubahan di sini dapat tertimpa saat reboot.
                    Edit persisten sebaiknya lewat file netplan baru/non-generated.
                </p>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'routing'">
            <GlassCard title="Routing and Gateways">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[680px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Tujuan</th>
                                <th class="px-2 py-2 font-medium">Via</th>
                                <th class="px-2 py-2 font-medium">Dev</th>
                                <th class="px-2 py-2 font-medium">Proto</th>
                                <th class="px-2 py-2 font-medium">Metric</th>
                                <th class="px-2 py-2 text-right font-medium">Aksi</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="(route, index) in routes" :key="index" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-white/80">{{ route.destination }}</td>
                                <td class="px-2 py-2.5 text-white/60">{{ route.via || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/60">{{ route.dev || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/45">{{ route.proto || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/45">{{ route.metric || '—' }}</td>
                                <td class="px-2 py-2.5 text-right">
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="routeDeleteTarget = route"
                                    >
                                        Hapus
                                    </button>
                                </td>
                            </tr>
                            <tr v-if="routes.length === 0">
                                <td colspan="6" class="px-2 py-6 text-center text-white/30">Tidak ada rute.</td>
                            </tr>
                        </tbody>
                    </table>
                </div>

                <form
                    class="mt-5 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                    @submit.prevent="confirmRouteAdd = true"
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Tujuan</span>
                        <input
                            v-model="routeDest"
                            type="text"
                            placeholder="default atau 192.0.2.0/24"
                            spellcheck="false"
                            class="glass-input w-44 font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Via gateway</span>
                        <input
                            v-model="routeVia"
                            type="text"
                            placeholder="103.245.39.1"
                            spellcheck="false"
                            class="glass-input w-36 font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Dev</span>
                        <select v-model="routeDev" class="glass-input w-32 font-mono text-xs">
                            <option value="">(otomatis)</option>
                            <option v-for="iface in interfaces" :key="iface.name" :value="iface.name">
                                {{ iface.name }}
                            </option>
                        </select>
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Metric</span>
                        <input
                            v-model="routeMetric"
                            type="text"
                            placeholder="100"
                            spellcheck="false"
                            class="glass-input w-24 font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="!routeDest.trim()"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Tambah rute…
                    </button>
                </form>
                <p v-if="errors.destination" class="mt-2 text-xs text-rose-300">{{ errors.destination }}</p>
                <p class="mt-3 text-xs text-white/35">
                    Rute runtime saja — hilang saat reboot kecuali ditambahkan ke Netplan.
                </p>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'hostname'">
            <div class="grid items-start gap-4 xl:grid-cols-2">
                <GlassCard title="Hostname">
                    <form class="flex flex-wrap items-end gap-2" @submit.prevent="confirmHostname = true">
                        <label class="block min-w-52 flex-1">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama host</span>
                            <input
                                v-model="hostnameInput"
                                type="text"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                        <button
                            type="submit"
                            :disabled="!hostnameInput.trim() || hostnameInput.trim() === currentHostname"
                            class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Terapkan…
                        </button>
                    </form>
                    <p v-if="errors.hostname" class="mt-2 text-xs text-rose-300">{{ errors.hostname }}</p>
                    <p class="mt-3 text-xs text-white/40">
                        Saat ini: <span class="font-mono text-white/70">{{ currentHostname }}</span>
                    </p>
                </GlassCard>

                <GlassCard title="DNS Client (Nameserver)">
                    <div class="flex flex-wrap gap-1.5">
                        <span
                            v-for="(ip, index) in nameservers"
                            :key="`${ip}-${index}`"
                            class="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-white/70"
                        >
                            {{ ip }}
                            <button
                                type="button"
                                class="text-rose-300 transition hover:text-white"
                                @click="nameservers.splice(index, 1)"
                            >
                                ×
                            </button>
                        </span>
                        <span v-if="nameservers.length === 0" class="text-xs text-white/30">Belum ada nameserver.</span>
                    </div>
                    <div class="mt-3 flex flex-wrap items-end gap-2">
                        <input
                            v-model="newNameserver"
                            type="text"
                            placeholder="8.8.8.8"
                            spellcheck="false"
                            class="glass-input w-44 font-mono text-xs"
                            @keyup.enter="addNameserver"
                        />
                        <button
                            type="button"
                            class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="addNameserver"
                        >
                            Tambah
                        </button>
                        <button
                            type="button"
                            :disabled="nameservers.length === 0"
                            class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                            @click="confirmDns = true"
                        >
                            Terapkan DNS…
                        </button>
                    </div>
                    <p v-if="errors.nameservers" class="mt-2 text-xs text-rose-300">{{ errors.nameservers }}</p>
                    <details class="mt-4">
                        <summary class="cursor-pointer text-xs text-indigo-300">Edit resolv.conf mentah…</summary>
                        <textarea v-model="resolvRaw" rows="8" spellcheck="false" class="glass-editor mt-2 resize-y" />
                        <button
                            type="button"
                            class="mt-2 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="confirmDnsRaw = true"
                        >
                            Simpan resolv.conf…
                        </button>
                        <p v-if="errors.content && activeTab === 'hostname'" class="mt-2 text-xs text-rose-300">
                            {{ errors.content }}
                        </p>
                    </details>
                </GlassCard>
            </div>
        </template>

        <template v-if="activeTab === 'hosts'">
            <GlassCard title="Host Addresses (/etc/hosts)">
                <p class="mb-3 text-xs leading-relaxed text-white/40">
                    Satu baris per entri: alamat IP diikuti satu atau beberapa nama host. Komentar diawali #. Di server
                    ini /etc/hosts dikelola cloud-init — perubahan dapat tertimpa dari template cloud-init saat reboot.
                </p>
                <textarea v-model="hostsRaw" rows="18" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                    <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>
                    <p v-else class="text-xs text-white/30">Format divalidasi sebelum disimpan.</p>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmHosts = true"
                    >
                        Simpan /etc/hosts…
                    </button>
                </div>
            </GlassCard>
        </template>

        <div
            v-if="ifaceTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="ifaceTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ ifaceTarget.up ? 'Aktifkan' : 'Nonaktifkan' }} antarmuka?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ ifaceTarget.iface.name }}</p>
                <p v-if="!ifaceTarget.up" class="mt-2 text-sm leading-relaxed text-amber-200/80">
                    Mematikan antarmuka dapat memutus koneksi panel bila antarmuka ini yang sedang dipakai. Helper
                    menolak bila antarmuka ini pemilik rute default.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="ifaceTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg px-4 py-2 text-xs font-semibold text-white shadow-lg transition hover:brightness-110"
                        :class="
                            ifaceTarget.up ? 'bg-emerald-500 shadow-emerald-500/25' : 'bg-rose-500 shadow-rose-500/25'
                        "
                        @click="submitIface"
                    >
                        {{ ifaceTarget.up ? 'Aktifkan' : 'Nonaktifkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRouteAdd"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRouteAdd = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Tambah rute?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">
                    ip route add {{ routeDest.trim()
                    }}<template v-if="routeVia.trim()"> via {{ routeVia.trim() }}</template
                    ><template v-if="routeDev"> dev {{ routeDev }}</template
                    ><template v-if="routeMetric.trim()"> metric {{ routeMetric.trim() }}</template>
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRouteAdd = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitRouteAdd"
                    >
                        Tambah rute
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="routeDeleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="routeDeleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus rute?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">
                    {{ routeDeleteTarget.raw }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="routeDeleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitRouteDelete"
                    >
                        Hapus rute
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmHostname"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmHostname = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ubah nama host?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Nama host menjadi <span class="font-mono text-white/80">{{ hostnameInput.trim() }}</span>. Beberapa
                    layanan mungkin perlu dimuat ulang agar memakai nama baru.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmHostname = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitHostname"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmDns"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmDns = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan nameserver?</h2>
                <p class="mt-2 font-mono text-xs leading-relaxed text-white/70">{{ nameservers.join('\n') }}</p>
                <p class="mt-2 text-sm text-white/50">
                    /etc/resolv.conf ditulis ulang hanya dengan baris nameserver di atas.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmDns = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitDns"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmDnsRaw"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmDnsRaw = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan resolv.conf?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Hanya baris nameserver, search, options, komentar, dan baris kosong yang diterima.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmDnsRaw = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitDnsRaw"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmHosts"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmHosts = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan /etc/hosts?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Setiap baris harus berisi IP yang valid diikuti minimal satu nama host.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmHosts = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitHosts"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
