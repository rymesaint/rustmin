<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Jail {
    name: string;
    currently_banned: number;
    banned_ips: string[];
    bantime: string;
    findtime: string;
    maxretry: string;
    logpath: string;
    enabled_local: boolean | null;
}

interface Props {
    user: string;
    hostname: string;
    available: boolean;
    jails: Jail[];
    rawLocal: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const selectedName = ref(props.jails[0]?.name ?? '');
const selected = computed(() => props.jails.find((jail) => jail.name === selectedName.value) ?? null);
const totalBanned = computed(() => props.jails.reduce((sum, jail) => sum + jail.currently_banned, 0));

type Fail2banTab = 'jails' | 'settings' | 'raw';

const TABS: { id: Fail2banTab; label: string }[] = [
    { id: 'jails', label: 'Status Jails' },
    { id: 'settings', label: 'Pengaturan Jail' },
    { id: 'raw', label: 'Edit jail.local' },
];

const activeTab = ref<Fail2banTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('fail2ban-active-tab') as Fail2banTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'jails';
        } catch {
            return 'jails';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('fail2ban-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

const banIp = ref('');
const banConfirm = ref(false);
const unbanTarget = ref<string | null>(null);

function submitBan() {
    if (!selected.value || !banIp.value.trim()) return;
    router.post(
        '/fail2ban/ban',
        { jail: selected.value.name, ip: banIp.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                banConfirm.value = false;
                banIp.value = '';
            },
        },
    );
}

function submitUnban() {
    if (!selected.value || !unbanTarget.value) return;
    router.post(
        '/fail2ban/unban',
        { jail: selected.value.name, ip: unbanTarget.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                unbanTarget.value = null;
            },
        },
    );
}

const SETTING_DEFS = [
    { key: 'enabled', label: 'Enabled', hint: 'true / false — ditulis ke jail.local' },
    { key: 'bantime', label: 'Bantime', hint: 'detik atau 10m / 1h / -1' },
    { key: 'findtime', label: 'Findtime', hint: 'detik atau 10m / 1h' },
    { key: 'maxretry', label: 'Maxretry', hint: 'jumlah percobaan' },
] as const;

type SettingKey = (typeof SETTING_DEFS)[number]['key'];

const settingValues = reactive<Record<SettingKey, string>>({
    enabled: 'true',
    bantime: '',
    findtime: '',
    maxretry: '',
});

const confirmSetting = ref<{ key: SettingKey; label: string } | null>(null);
const settingBusy = ref(false);

watch(selected, (jail) => {
    if (jail) {
        settingValues.enabled = jail.enabled_local === null ? 'true' : String(jail.enabled_local);
        settingValues.bantime = jail.bantime;
        settingValues.findtime = jail.findtime;
        settingValues.maxretry = jail.maxretry;
    }
});

function submitSetting() {
    if (!selected.value || !confirmSetting.value) return;
    const key = confirmSetting.value.key;
    settingBusy.value = true;
    router.post(
        '/fail2ban/setting',
        { jail: selected.value.name, key, value: settingValues[key] },
        {
            preserveScroll: true,
            onFinish: () => {
                settingBusy.value = false;
                confirmSetting.value = null;
            },
        },
    );
}

function submitDefaultSetting() {
    // Pengaturan default global memakai jail semu DEFAULT lewat jalur yang sama.
    if (!confirmSetting.value) return;
    const key = confirmSetting.value.key;
    if (key === 'enabled') return;
    settingBusy.value = true;
    router.post(
        '/fail2ban/setting',
        { jail: 'DEFAULT', key, value: settingValues[key] },
        {
            preserveScroll: true,
            onFinish: () => {
                settingBusy.value = false;
                confirmSetting.value = null;
            },
        },
    );
}

const raw = ref(props.rawLocal);
const confirmRaw = ref(false);
const rawBusy = ref(false);

watch(
    () => props.rawLocal,
    (value) => {
        raw.value = value;
    },
);

function submitRaw() {
    rawBusy.value = true;
    router.post(
        '/fail2ban/save-local',
        { content: raw.value },
        {
            preserveScroll: true,
            onFinish: () => {
                rawBusy.value = false;
                confirmRaw.value = false;
            },
        },
    );
}

function enabledLabel(jail: Jail): string {
    if (jail.enabled_local === null) return 'bawaan';
    return jail.enabled_local ? 'aktif (jail.local)' : 'nonaktif (jail.local)';
}
</script>

<template>
    <Head title="Fail2Ban Intrusion Detector" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Fail2Ban Intrusion Detector" subtitle="Sistem">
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

        <template v-if="activeTab === 'jails'">
            <div class="grid gap-4 md:grid-cols-3">
                <GlassCard title="Status Fail2Ban">
                    <p class="text-2xl font-semibold" :class="available ? 'text-emerald-300' : 'text-rose-300'">
                        {{ available ? 'Terpasang' : 'Tidak terpasang' }}
                    </p>
                    <p class="mt-1 text-xs text-white/40">fail2ban-client tersedia di server.</p>
                </GlassCard>
                <GlassCard title="Jumlah Jail">
                    <p class="text-2xl font-semibold">{{ jails.length }}</p>
                </GlassCard>
                <GlassCard title="Total IP Terblokir">
                    <p class="text-2xl font-semibold text-rose-300">{{ totalBanned }}</p>
                    <button
                        type="button"
                        class="mt-2 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="router.post('/fail2ban/reload', {}, { preserveScroll: true })"
                    >
                        Reload Fail2Ban
                    </button>
                </GlassCard>
            </div>

            <GlassCard title="Jail">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[760px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Jail</th>
                                <th class="px-2 py-2 font-medium">Terblokir</th>
                                <th class="px-2 py-2 font-medium">Bantime</th>
                                <th class="px-2 py-2 font-medium">Findtime</th>
                                <th class="px-2 py-2 font-medium">Maxretry</th>
                                <th class="px-2 py-2 font-medium">Status lokal</th>
                                <th class="px-2 py-2 text-right font-medium">Aksi</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="jail in jails"
                                :key="jail.name"
                                class="cursor-pointer transition hover:bg-white/[0.03]"
                                :class="jail.name === selectedName ? 'bg-white/[0.04]' : ''"
                                @click="selectedName = jail.name"
                            >
                                <td class="px-2 py-2.5 text-white/80">{{ jail.name }}</td>
                                <td class="px-2 py-2.5 text-rose-300">{{ jail.currently_banned }}</td>
                                <td class="px-2 py-2.5 text-white/50">{{ jail.bantime }}d</td>
                                <td class="px-2 py-2.5 text-white/50">{{ jail.findtime }}d</td>
                                <td class="px-2 py-2.5 text-white/50">{{ jail.maxretry }}</td>
                                <td class="px-2 py-2.5 text-white/45">{{ enabledLabel(jail) }}</td>
                                <td class="px-2 py-2.5 text-right">
                                    <span
                                        class="text-[11px]"
                                        :class="jail.name === selectedName ? 'text-indigo-300' : 'text-white/35'"
                                    >
                                        {{ jail.name === selectedName ? 'dipilih' : 'detail' }}
                                    </span>
                                </td>
                            </tr>
                            <tr v-if="jails.length === 0">
                                <td colspan="7" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada jail aktif. Fail2Ban mungkin berhenti.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>

            <GlassCard v-if="selected" :title="`Detail Jail: ${selected.name}`">
                <p class="mb-1 font-mono text-[11px] text-white/35">logpath: {{ selected.logpath || '—' }}</p>
                <h3 class="mb-2 mt-4 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                    IP terblokir ({{ selected.banned_ips.length }})
                </h3>
                <div class="flex flex-wrap gap-1.5">
                    <span
                        v-for="ip in selected.banned_ips"
                        :key="ip"
                        class="inline-flex items-center gap-1.5 rounded-full border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 font-mono text-[11px] text-rose-200"
                    >
                        {{ ip }}
                        <button
                            type="button"
                            class="text-rose-300 transition hover:text-white"
                            title="Buka blokir"
                            @click="unbanTarget = ip"
                        >
                            ×
                        </button>
                    </span>
                    <span v-if="selected.banned_ips.length === 0" class="text-xs text-white/30"
                        >Tidak ada IP terblokir di jail ini.</span
                    >
                </div>

                <form
                    class="mt-5 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                    @submit.prevent="banConfirm = true"
                >
                    <label class="block min-w-48 flex-1">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Blokir IP manual</span
                        >
                        <input
                            v-model="banIp"
                            type="text"
                            placeholder="192.0.2.10"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="!banIp.trim()"
                        class="rounded-xl bg-rose-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Blokir
                    </button>
                </form>
                <p v-if="errors.ip" class="mt-2 text-xs text-rose-300">{{ errors.ip }}</p>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'settings'">
            <GlassCard title="Pengaturan Jail">
                <label class="mb-4 block w-64">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Jail</span>
                    <select v-model="selectedName" class="glass-input font-mono text-xs">
                        <option v-for="jail in jails" :key="jail.name" :value="jail.name">{{ jail.name }}</option>
                    </select>
                </label>
                <p v-if="!selected" class="text-xs text-white/35">
                    Tidak ada jail yang dipilih. Pilih jail dari tab Status Jails.
                </p>
                <template v-else>
                    <div class="space-y-3">
                        <div
                            v-for="def in SETTING_DEFS"
                            :key="def.key"
                            class="flex flex-wrap items-end justify-between gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-3.5"
                        >
                            <label class="min-w-44 flex-1">
                                <span class="block text-sm font-medium text-white/80">{{ def.label }}</span>
                                <span class="block text-[11px] text-white/35">{{ def.hint }}</span>
                                <select
                                    v-if="def.key === 'enabled'"
                                    v-model="settingValues[def.key]"
                                    class="glass-input mt-2 font-mono text-xs"
                                >
                                    <option value="true">true</option>
                                    <option value="false">false</option>
                                </select>
                                <input
                                    v-else
                                    v-model="settingValues[def.key]"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input mt-2 font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="confirmSetting = def"
                            >
                                Terapkan
                            </button>
                        </div>
                    </div>
                    <p v-if="errors.value" class="mt-3 text-xs text-rose-300">{{ errors.value }}</p>
                    <p class="mt-3 text-xs leading-relaxed text-white/35">
                        Pengaturan ditulis ke bagian jail ini di /etc/fail2ban/jail.local (cadangan .bak.panel-*
                        dibuat), divalidasi `fail2ban-client -t`, lalu Fail2Ban dimuat ulang. Nilai di sini adalah nilai
                        efektif dari `fail2ban-client get`.
                    </p>
                    <button
                        type="button"
                        class="mt-3 text-xs text-indigo-300 underline-offset-2 transition hover:underline"
                        @click="confirmSetting = { key: 'bantime', label: 'Bantime DEFAULT (semua jail)' }"
                    >
                        Terapkan bantime sebagai DEFAULT global…
                    </button>
                </template>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'raw'">
            <GlassCard title="Edit jail.local (Mentah)">
                <textarea v-model="raw" rows="16" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                    <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>
                    <p v-else class="text-xs text-white/30">
                        /etc/fail2ban/jail.local — divalidasi `fail2ban-client -t` sebelum disimpan.
                    </p>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmRaw = true"
                    >
                        Simpan jail.local
                    </button>
                </div>
            </GlassCard>
        </template>

        <div
            v-if="banConfirm && selected"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="banConfirm = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Blokir IP?</h2>
                <p class="mt-2 text-sm text-white/50">
                    <span class="font-mono text-white/80">{{ banIp.trim() }}</span> akan diblokir di jail
                    <span class="font-mono text-white/80">{{ selected.name }}</span> selama bantime.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="banConfirm = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitBan"
                    >
                        Blokir IP
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="unbanTarget && selected"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="unbanTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buka blokir IP?</h2>
                <p class="mt-2 text-sm text-white/50">
                    <span class="font-mono text-white/80">{{ unbanTarget }}</span> dibuka blokirnya di jail
                    <span class="font-mono text-white/80">{{ selected.name }}</span>.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="unbanTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitUnban"
                    >
                        Buka blokir
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmSetting"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetting = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan pengaturan?</h2>
                <p class="mt-2 text-sm text-white/50">
                    <span class="font-mono text-white/80">{{ confirmSetting.label }}</span> =
                    <span class="font-mono text-white/80">{{ settingValues[confirmSetting.key] }}</span>
                    <span v-if="confirmSetting.label.includes('DEFAULT')"> (global)</span>
                    <span v-else-if="selected">
                        untuk jail <span class="font-mono text-white/80">{{ selected.name }}</span></span
                    >
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSetting = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="settingBusy"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="confirmSetting.label.includes('DEFAULT') ? submitDefaultSetting() : submitSetting()"
                    >
                        {{ settingBusy ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRaw"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRaw = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan jail.local?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Konfigurasi divalidasi `fail2ban-client -t` sebelum disimpan; bila gagal, file asli tidak berubah.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRaw = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="rawBusy"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitRaw"
                    >
                        {{ rawBusy ? 'Menyimpan…' : 'Simpan' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
