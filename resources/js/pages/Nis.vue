<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface NisMap {
    name: string;
    size: number;
    modified: number;
}

interface ClientConfig {
    domain: string;
    servers: string[];
}

interface Props {
    user: string;
    hostname: string;
    installed: boolean;
    client: ClientConfig;
    defaultNis: [string, string][];
    nsswitch: string[];
    ypwhich: string;
    ypbindStatus: string;
    ypservStatus: string;
    rpcbindStatus: string;
    maps: NisMap[];
    securenets: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

type NisTab = 'client' | 'services' | 'server' | 'tables' | 'security';

const TABS: { id: NisTab; label: string }[] = [
    { id: 'client', label: 'NIS Client' },
    { id: 'services', label: 'Client Services' },
    { id: 'server', label: 'NIS Server' },
    { id: 'tables', label: 'NIS Table' },
    { id: 'security', label: 'Server Security' },
];

const activeTab = ref<NisTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('nis-active-tab') as NisTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'client';
        } catch {
            return 'client';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('nis-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

// Log langsung untuk setup / make maps

const showLog = ref(false);
const logTitle = ref('');
const logLines = ref<string[]>([]);
const logPre = ref<HTMLPreElement | null>(null);
let logSource: EventSource | null = null;

function closeLogSource() {
    if (logSource) {
        logSource.close();
        logSource = null;
    }
}

function connectLog(op: 'setup' | 'make', title: string) {
    closeLogSource();
    logLines.value = [];
    logTitle.value = title;
    showLog.value = true;
    logSource = new EventSource(`/nis/op-log?op=${op}`);
    logSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;
        if (data === '</stream>') {
            closeLogSource();
            setTimeout(() => router.reload(), 800);
            return;
        }
        logLines.value.push(data);
        if (logLines.value.length > 1000) {
            logLines.value.splice(0, logLines.value.length - 1000);
        }
        nextTick(() => {
            if (logPre.value) logPre.value.scrollTop = logPre.value.scrollHeight;
        });
    });
}

function closeLog() {
    closeLogSource();
    showLog.value = false;
}

onUnmounted(closeLogSource);

const confirmSetup = ref(false);
const confirmMake = ref(false);

function submitSetup() {
    router.post(
        '/nis/setup',
        {},
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmSetup.value = false;
                connectLog('setup', 'Instalasi NIS');
            },
        },
    );
}

function submitMake() {
    router.post(
        '/nis/make-maps',
        {},
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmMake.value = false;
                connectLog('make', 'Buat ulang map NIS');
            },
        },
    );
}

// Client

const clientDomain = ref(props.client.domain);
const clientServersText = ref(props.client.servers.join('\n'));
const confirmClient = ref(false);

function submitClient() {
    const servers = clientServersText.value
        .split('\n')
        .map((s) => s.trim())
        .filter(Boolean);
    router.post(
        '/nis/client-apply',
        { domain: clientDomain.value.trim(), servers },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmClient.value = false;
            },
        },
    );
}

// Services

const SERVICES = [
    { name: 'ypbind', label: 'NIS Client (ypbind)', status: computed(() => props.ypbindStatus) },
    { name: 'ypserv', label: 'NIS Server (ypserv)', status: computed(() => props.ypservStatus) },
    { name: 'rpcbind', label: 'RPC Bind (rpcbind)', status: computed(() => props.rpcbindStatus) },
];

const serviceTarget = ref<{ service: string; action: string } | null>(null);

function submitService() {
    if (!serviceTarget.value) return;
    router.post(
        '/nis/service',
        { service: serviceTarget.value.service, action: serviceTarget.value.action },
        {
            preserveScroll: true,
            onSuccess: () => {
                serviceTarget.value = null;
            },
        },
    );
}

// Server

function defaultValue(key: string): string {
    return props.defaultNis.find(([name]) => name === key)?.[1] ?? '';
}

const nissserver = ref(defaultValue('NISSERVER') === 'yes');
const nisclient = ref(defaultValue('NISCLIENT') === 'yes');
const confirmServer = ref(false);

function submitServer() {
    router.post(
        '/nis/server-apply',
        { nissserver: nissserver.value, nisclient: nisclient.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmServer.value = false;
            },
        },
    );
}

// NIS table

const selectedMap = ref('');
const mapContent = ref('');
const mapMessage = ref('');
const mapLoading = ref(false);
const confirmMapSave = ref(false);

async function openMap(name: string) {
    selectedMap.value = name;
    mapMessage.value = '';
    mapLoading.value = true;
    try {
        const response = await fetch(`/nis/table-read?map=${encodeURIComponent(name)}`, {
            headers: { Accept: 'application/json' },
        });
        const data = (await response.json()) as { content: string; exists: boolean; message: string };
        mapContent.value = data.content;
        mapMessage.value = data.message || (data.exists ? '' : 'Map tidak ditemukan.');
    } catch {
        mapMessage.value = 'Map tidak dapat dibaca.';
    } finally {
        mapLoading.value = false;
    }
}

function submitMapSave() {
    router.post(
        '/nis/table-save',
        { map: selectedMap.value, content: mapContent.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmMapSave.value = false;
            },
        },
    );
}

function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

// Server security

const securenetsText = ref(props.securenets);
const confirmSecurenets = ref(false);

watch(
    () => props.securenets,
    (value) => {
        securenetsText.value = value;
    },
);

function submitSecurenets() {
    router.post(
        '/nis/securenets',
        { content: securenetsText.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmSecurenets.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="NIS Client and Server" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="NIS Client and Server" subtitle="Sistem">
        <GlassCard v-if="!installed" title="NIS Belum Terpasang">
            <p class="text-xs leading-relaxed text-white/50">
                Paket NIS (ypbind/ypserv) belum terpasang di server ini. Pasang sekarang untuk membuka pengaturan client
                dan server di tab-tab di bawah.
            </p>
            <button
                type="button"
                class="mt-4 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                @click="confirmSetup = true"
            >
                Setup / Install NIS…
            </button>
        </GlassCard>

        <template v-else>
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

            <template v-if="activeTab === 'client'">
                <div class="grid items-start gap-4 xl:grid-cols-2">
                    <GlassCard title="NIS Client">
                        <form class="space-y-3" @submit.prevent="confirmClient = true">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Domain NIS</span
                                >
                                <input
                                    v-model="clientDomain"
                                    type="text"
                                    placeholder="example.co.id"
                                    spellcheck="false"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Server NIS (satu per baris)</span
                                >
                                <textarea
                                    v-model="clientServersText"
                                    rows="4"
                                    spellcheck="false"
                                    placeholder="nis.example.co.id"
                                    class="glass-editor resize-y font-mono text-xs"
                                />
                            </label>
                            <p v-if="errors.domain" class="text-xs text-rose-300">{{ errors.domain }}</p>
                            <button
                                type="submit"
                                :disabled="!clientDomain.trim() || !clientServersText.trim()"
                                class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                            >
                                Terapkan client…
                            </button>
                        </form>
                        <p class="mt-3 text-xs leading-relaxed text-white/35">
                            Menulis /etc/yp.conf, menambahkan sumber `nis` ke passwd/group/shadow/hosts di
                            /etc/nsswitch.conf (dengan cadangan), lalu memulai ulang ypbind.
                        </p>
                    </GlassCard>

                    <GlassCard title="Status Client">
                        <p class="text-[11px] uppercase tracking-wider text-white/40">Server terikat (ypwhich)</p>
                        <pre class="glass-editor mt-2 max-h-40 overflow-y-auto whitespace-pre-wrap text-[11px]">{{
                            ypwhich || '(belum terikat)'
                        }}</pre>
                        <h3 class="mb-2 mt-5 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                            nsswitch.conf (terkait)
                        </h3>
                        <ul class="space-y-1 font-mono text-[11px] text-white/55">
                            <li v-for="line in nsswitch" :key="line">{{ line }}</li>
                            <li v-if="nsswitch.length === 0" class="text-white/30">Tidak ada baris terkait.</li>
                        </ul>
                    </GlassCard>
                </div>
            </template>

            <template v-if="activeTab === 'services'">
                <div class="grid items-start gap-4 md:grid-cols-3">
                    <GlassCard v-for="svc in SERVICES" :key="svc.name" :title="svc.label">
                        <p
                            class="font-mono text-sm"
                            :class="svc.status.value === 'active' ? 'text-emerald-300' : 'text-white/45'"
                        >
                            {{ svc.status.value }}
                        </p>
                        <div class="mt-4 flex flex-wrap gap-1.5">
                            <button
                                type="button"
                                class="rounded-lg border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1.5 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                                @click="serviceTarget = { service: svc.name, action: 'start' }"
                            >
                                Start
                            </button>
                            <button
                                type="button"
                                class="rounded-lg border border-amber-400/25 bg-amber-400/10 px-2.5 py-1.5 text-[11px] font-medium text-amber-200 transition hover:bg-amber-400/20"
                                @click="serviceTarget = { service: svc.name, action: 'restart' }"
                            >
                                Restart
                            </button>
                            <button
                                type="button"
                                class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-2.5 py-1.5 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                @click="serviceTarget = { service: svc.name, action: 'stop' }"
                            >
                                Stop
                            </button>
                        </div>
                    </GlassCard>
                </div>
                <p class="text-xs text-white/35">
                    Layanan yang dipakai NIS client/server. Stop ypbind memutus lookup NIS sampai dimulai ulang.
                </p>
            </template>

            <template v-if="activeTab === 'server'">
                <div class="grid items-start gap-4 xl:grid-cols-2">
                    <GlassCard title="NIS Server">
                        <label class="flex cursor-pointer items-center gap-2.5 text-sm text-white/75">
                            <input v-model="nissserver" type="checkbox" class="glass-check" />
                            Jalankan sebagai NIS server (NISSERVER)
                        </label>
                        <label class="mt-3 flex cursor-pointer items-center gap-2.5 text-sm text-white/75">
                            <input v-model="nisclient" type="checkbox" class="glass-check" />
                            Gunakan NIS sebagai client (NISCLIENT)
                        </label>
                        <button
                            type="button"
                            class="mt-5 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="confirmServer = true"
                        >
                            Terapkan…
                        </button>
                        <p class="mt-3 text-xs leading-relaxed text-white/35">
                            Menulis NISSERVER/NISCLIENT di /etc/default/nis. Restart ypserv setelah perubahan.
                        </p>
                        <div class="mt-4 border-t border-white/10 pt-4">
                            <button
                                type="button"
                                class="rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                @click="confirmMake = true"
                            >
                                Buat ulang semua map NIS…
                            </button>
                            <p class="mt-2 text-xs text-white/35">
                                Menjalankan make di /var/yp dari file sumber saat ini.
                            </p>
                        </div>
                    </GlassCard>

                    <GlassCard title="Status Server">
                        <dl class="space-y-2.5 text-sm">
                            <div class="flex items-center justify-between">
                                <dt class="text-white/45">ypserv</dt>
                                <dd
                                    class="font-mono"
                                    :class="ypservStatus === 'active' ? 'text-emerald-300' : 'text-white/40'"
                                >
                                    {{ ypservStatus }}
                                </dd>
                            </div>
                            <div class="flex items-center justify-between">
                                <dt class="text-white/45">ypbind</dt>
                                <dd
                                    class="font-mono"
                                    :class="ypbindStatus === 'active' ? 'text-emerald-300' : 'text-white/40'"
                                >
                                    {{ ypbindStatus }}
                                </dd>
                            </div>
                        </dl>
                        <ul class="mt-4 divide-y divide-white/5 font-mono text-[11px] text-white/45">
                            <li v-for="[key, value] in defaultNis" :key="key" class="flex justify-between py-1.5">
                                <span>{{ key }}</span><span class="text-white/70">{{ value }}</span>
                            </li>
                        </ul>
                    </GlassCard>
                </div>
            </template>

            <template v-if="activeTab === 'tables'">
                <div class="grid items-start gap-4 xl:grid-cols-2">
                    <GlassCard title="Daftar Map NIS">
                        <div class="space-y-1 font-mono text-xs">
                            <button
                                v-for="map in maps"
                                :key="map.name"
                                type="button"
                                class="flex w-full items-center justify-between gap-3 rounded-lg border px-3 py-2 text-left transition"
                                :class="
                                    map.name === selectedMap
                                        ? 'border-indigo-400/40 bg-indigo-400/10 text-white'
                                        : 'border-white/[0.07] bg-white/[0.02] text-white/65 hover:border-white/20'
                                "
                                @click="openMap(map.name)"
                            >
                                <span class="truncate">{{ map.name }}</span>
                                <span class="shrink-0 text-white/35">{{ formatSize(map.size) }}</span>
                            </button>
                            <p v-if="maps.length === 0" class="px-1 py-4 text-center text-white/30">
                                Tidak ada file sumber map di /var/yp/src.
                            </p>
                        </div>
                    </GlassCard>

                    <GlassCard :title="selectedMap ? `Map: ${selectedMap}` : 'Editor Map NIS'">
                        <p v-if="!selectedMap" class="text-xs text-white/40">
                            Pilih map di kiri untuk mengedit file sumbernya (/var/yp/src/…). Setelah disimpan, jalankan
                            “Buat ulang semua map NIS” di tab NIS Server.
                        </p>
                        <template v-else>
                            <p v-if="mapLoading" class="text-xs text-white/40">Membaca map…</p>
                            <p v-if="mapMessage" class="mb-2 text-xs text-amber-200/80">{{ mapMessage }}</p>
                            <textarea
                                v-if="!mapLoading"
                                v-model="mapContent"
                                rows="18"
                                spellcheck="false"
                                class="glass-editor resize-y"
                            />
                            <div class="mt-3 flex items-center justify-between gap-3">
                                <p v-if="errors.map" class="text-xs text-rose-300">{{ errors.map }}</p>
                                <p v-else class="text-xs text-white/30">
                                    Cadangan .bak.panel-* dibuat sebelum ditimpa.
                                </p>
                                <button
                                    type="button"
                                    :disabled="mapLoading"
                                    class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                                    @click="confirmMapSave = true"
                                >
                                    Simpan map…
                                </button>
                            </div>
                        </template>
                    </GlassCard>
                </div>
            </template>

            <template v-if="activeTab === 'security'">
                <GlassCard title="Server Security (securenets)">
                    <p class="mb-3 text-xs leading-relaxed text-white/40">
                        Hanya jaringan pada baris berikut yang boleh meminta data NIS ke server ini. Satu baris per
                        entri: alamat IP dan opsional netmask. Restart ypserv setelah perubahan.
                    </p>
                    <textarea v-model="securenetsText" rows="12" spellcheck="false" class="glass-editor resize-y" />
                    <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                        <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>
                        <p v-else class="font-mono text-[11px] text-white/30">/var/yp/securenets</p>
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="confirmSecurenets = true"
                        >
                            Simpan securenets…
                        </button>
                    </div>
                </GlassCard>
            </template>
        </template>

        <GlassCard v-if="showLog" :title="`Log: ${logTitle}`">
            <template #actions>
                <button type="button" class="text-xs text-white/40 transition hover:text-white" @click="closeLog">
                    Tutup
                </button>
            </template>
            <pre
                ref="logPre"
                class="glass-editor max-h-96 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed"
                >{{ logLines.join('\n') || 'Menunggu output…' }}</pre>
        </GlassCard>

        <div
            v-if="confirmSetup"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetup = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Install paket NIS?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Paket <span class="font-mono text-white/80">nis</span> (ypbind + ypserv) dipasang via apt di
                    background dengan log langsung.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSetup = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitSetup"
                    >
                        Install NIS
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmClient"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmClient = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan NIS client?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Domain <span class="font-mono text-white/80">{{ clientDomain.trim() }}</span> dengan server
                    <span class="font-mono text-white/80">{{
                        clientServersText
                            .split('\n')
                            .filter((s) => s.trim())
                            .join(', ')
                    }}</span
                    >. nsswitch.conf akan ditambah sumber nis dan ypbind dimulai ulang.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmClient = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitClient"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="serviceTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="serviceTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ serviceTarget.action }} {{ serviceTarget.service }}?</h2>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="serviceTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitService"
                    >
                        Jalankan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmServer"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmServer = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan konfigurasi server?</h2>
                <p class="mt-2 font-mono text-xs text-white/70">
                    NISSERVER={{ nissserver ? 'yes' : 'no' }} · NISCLIENT={{ nisclient ? 'yes' : 'no' }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmServer = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitServer"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmMake"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmMake = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat ulang map NIS?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Menjalankan <span class="font-mono text-white/80">make</span> di /var/yp dari file sumber saat ini,
                    dengan log langsung.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmMake = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitMake"
                    >
                        Buat ulang map
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmMapSave"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmMapSave = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan map {{ selectedMap }}?</h2>
                <p class="mt-2 text-sm text-white/50">
                    File sumber map ditimpa (cadangan .bak.panel-* dibuat). Map aktif baru berlaku setelah “Buat ulang
                    semua map NIS”.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmMapSave = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitMapSave"
                    >
                        Simpan map
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmSecurenets"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSecurenets = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan securenets?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Hanya jaringan yang terdaftar yang dapat meminta data NIS. Restart ypserv setelah menyimpan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSecurenets = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitSecurenets"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
