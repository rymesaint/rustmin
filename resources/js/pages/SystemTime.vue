<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface TimeStatus {
    local_time: string;
    universal_time: string;
    rtc_time: string;
    timezone: string;
    synchronized: boolean;
    ntp_service: string;
    raw: string;
}

interface Props {
    user: string;
    hostname: string;
    status: TimeStatus;
    timezones: string[];
    servers: string[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

// Set waktu

const datetimeLocal = ref('');
const confirmDatetime = ref(false);

function submitDatetime() {
    const value = datetimeLocal.value.replace('T', ' ');
    router.post(
        '/time/set-datetime',
        { datetime: value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmDatetime.value = false;
            },
        },
    );
}

// Timezone

const timezonePick = ref(props.status.timezone);
const confirmTimezone = ref(false);
const timezoneOptions = computed(() => props.timezones.map((zone) => ({ value: zone, label: zone })));

function submitTimezone() {
    router.post(
        '/time/set-timezone',
        { timezone: timezonePick.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmTimezone.value = false;
            },
        },
    );
}

// NTP

const ntpConfirm = ref<'enable' | 'disable' | 'sync' | null>(null);

function submitNtp() {
    if (!ntpConfirm.value) return;
    const action = ntpConfirm.value;
    if (action === 'sync') {
        router.post(
            '/time/sync',
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    ntpConfirm.value = null;
                },
            },
        );
    } else {
        router.post(
            '/time/set-ntp',
            { enabled: action === 'enable' },
            {
                preserveScroll: true,
                onSuccess: () => {
                    ntpConfirm.value = null;
                },
            },
        );
    }
}

// Server waktu

const servers = ref<string[]>([...props.servers]);
const newServer = ref('');
const confirmServers = ref(false);

function addServer() {
    const value = newServer.value.trim();
    if (value && !servers.value.includes(value)) {
        servers.value.push(value);
    }
    newServer.value = '';
}

function submitServers() {
    router.post(
        '/time/servers',
        { servers: [...servers.value] },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmServers.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="System Time" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="System Time" subtitle="Sistem">
        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Waktu Saat Ini">
                <dl class="space-y-2.5 text-sm">
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">Waktu lokal</dt>
                        <dd class="text-right font-mono text-white/85">{{ status.local_time || '—' }}</dd>
                    </div>
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">Universal (UTC)</dt>
                        <dd class="text-right font-mono text-white/70">{{ status.universal_time || '—' }}</dd>
                    </div>
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">RTC</dt>
                        <dd class="text-right font-mono text-white/70">{{ status.rtc_time || '—' }}</dd>
                    </div>
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">Zona waktu</dt>
                        <dd class="text-right font-mono text-white/85">{{ status.timezone || '—' }}</dd>
                    </div>
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">Sinkronisasi</dt>
                        <dd :class="status.synchronized ? 'text-emerald-300' : 'text-amber-300'">
                            {{ status.synchronized ? 'tersinkron' : 'belum sinkron' }}
                        </dd>
                    </div>
                    <div class="flex items-baseline justify-between gap-4">
                        <dt class="text-white/45">Layanan NTP</dt>
                        <dd class="font-mono text-white/70">{{ status.ntp_service || '—' }}</dd>
                    </div>
                </dl>
                <details class="mt-4">
                    <summary class="cursor-pointer text-xs text-indigo-300">Output timedatectl…</summary>
                    <pre class="glass-editor mt-2 max-h-56 overflow-y-auto whitespace-pre-wrap text-[11px]">{{
                        status.raw
                    }}</pre>
                </details>
            </GlassCard>

            <GlassCard title="Set Time">
                <p class="mb-3 text-xs leading-relaxed text-white/40">
                    Mengubah waktu sistem akan mematikan NTP sementara (timedatectl set-time). Aktifkan lagi
                    sinkronisasi setelahnya bila perlu.
                </p>
                <form class="flex flex-wrap items-end gap-2" @submit.prevent="confirmDatetime = true">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Tanggal &amp; waktu (lokal)</span
                        >
                        <input
                            v-model="datetimeLocal"
                            type="datetime-local"
                            class="glass-input w-60 font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="!datetimeLocal"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Terapkan waktu…
                    </button>
                </form>
                <p v-if="errors.datetime" class="mt-2 text-xs text-rose-300">{{ errors.datetime }}</p>
            </GlassCard>
        </div>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Change Timezone">
                <p class="mb-3 text-xs text-white/40">
                    Saat ini: <span class="font-mono text-white/70">{{ status.timezone }}</span>
                </p>
                <div class="flex flex-wrap items-end gap-2">
                    <SearchableSelect
                        :model-value="timezonePick"
                        :options="timezoneOptions"
                        placeholder="Cari zona waktu…"
                        class="min-w-56 flex-1"
                        @update:model-value="timezonePick = $event"
                    />
                    <button
                        type="button"
                        :disabled="!timezonePick || timezonePick === status.timezone"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="confirmTimezone = true"
                    >
                        Terapkan zona…
                    </button>
                </div>
                <p v-if="errors.timezone" class="mt-2 text-xs text-rose-300">{{ errors.timezone }}</p>
            </GlassCard>

            <GlassCard title="Time Server Sync">
                <p class="mb-3 text-xs leading-relaxed text-white/40">
                    Sinkronisasi memakai systemd-timesyncd. Server waktu disimpan ke
                    <span class="font-mono text-white/60">/etc/systemd/timesyncd.conf.d/panel.conf</span> lalu layanan
                    dimulai ulang.
                </p>
                <div class="flex flex-wrap gap-1.5">
                    <span
                        v-for="(server, index) in servers"
                        :key="`${server}-${index}`"
                        class="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-white/70"
                    >
                        {{ server }}
                        <button
                            type="button"
                            class="text-rose-300 transition hover:text-white"
                            @click="servers.splice(index, 1)"
                        >
                            ×
                        </button>
                    </span>
                    <span v-if="servers.length === 0" class="text-xs text-white/30"
                        >Belum ada server khusus (bawaan distribusi).</span
                    >
                </div>
                <div class="mt-3 flex flex-wrap items-end gap-2">
                    <input
                        v-model="newServer"
                        type="text"
                        placeholder="pool.ntp.org"
                        spellcheck="false"
                        class="glass-input w-52 font-mono text-xs"
                        @keyup.enter="addServer"
                    />
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="addServer"
                    >
                        Tambah
                    </button>
                    <button
                        type="button"
                        :disabled="servers.length === 0"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="confirmServers = true"
                    >
                        Terapkan server…
                    </button>
                </div>
                <p v-if="errors.servers" class="mt-2 text-xs text-rose-300">{{ errors.servers }}</p>
                <div class="mt-4 flex flex-wrap gap-2 border-t border-white/10 pt-4">
                    <button
                        type="button"
                        class="rounded-lg border border-emerald-400/25 bg-emerald-400/10 px-3 py-2 text-xs font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                        @click="ntpConfirm = 'sync'"
                    >
                        Sinkronkan sekarang…
                    </button>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="ntpConfirm = 'enable'"
                    >
                        Aktifkan NTP…
                    </button>
                    <button
                        type="button"
                        class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs font-medium text-rose-300 transition hover:bg-rose-400/20"
                        @click="ntpConfirm = 'disable'"
                    >
                        Matikan NTP…
                    </button>
                </div>
            </GlassCard>
        </div>

        <div
            v-if="confirmDatetime"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmDatetime = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ubah waktu sistem?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ datetimeLocal.replace('T', ' ') }}</p>
                <p class="mt-2 text-sm text-white/50">
                    Waktu lokal sistem langsung diubah. Log dan jadwal berbasis waktu dapat terpengaruh.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmDatetime = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitDatetime"
                    >
                        Terapkan waktu
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmTimezone"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmTimezone = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ubah zona waktu?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ timezonePick }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmTimezone = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitTimezone"
                    >
                        Terapkan zona
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmServers"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmServers = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan server waktu?</h2>
                <p class="mt-2 font-mono text-xs leading-relaxed text-white/70">{{ servers.join('\n') }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmServers = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitServers"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="ntpConfirm"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="ntpConfirm = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">
                    {{
                        ntpConfirm === 'sync'
                            ? 'Sinkronkan waktu sekarang?'
                            : ntpConfirm === 'enable'
                              ? 'Aktifkan NTP?'
                              : 'Matikan NTP?'
                    }}
                </h2>
                <p class="mt-2 text-sm text-white/50">
                    {{
                        ntpConfirm === 'sync'
                            ? 'NTP diaktifkan dan systemd-timesyncd dimulai ulang untuk menyelaraskan waktu.'
                            : 'Sinkronisasi waktu otomatis melalui NTP dimatikan/menyala melalui timedatectl.'
                    }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="ntpConfirm = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitNtp"
                    >
                        Jalankan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
