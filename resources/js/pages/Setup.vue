<script setup lang="ts">
import { Head, Link, router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, reactive, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Props {
    user: string;
    hostname: string;
    stage: string;
    passwordMinLength: number;
    setupCompleted: boolean;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

// Langkah 1: admin pertama

const adminForm = reactive({
    username: '',
    password: '',
    password_confirmation: '',
});

function submitAdmin() {
    router.post('/setup/admin', { ...adminForm }, { preserveScroll: true });
}

// Langkah 2: checklist hardening

interface ChecklistItem {
    id: string;
    label: string;
    hint: string;
    danger?: boolean;
}

const CHECKLIST: ChecklistItem[] = [
    {
        id: 'ntp',
        label: 'Sinkronisasi waktu (NTP)',
        hint: 'Mengaktifkan systemd-timesyncd agar jam server selalu akurat.',
    },
    {
        id: 'fail2ban',
        label: 'Aktifkan Fail2Ban',
        hint: 'Detektor intrusi untuk SSH dan layanan lain (bila terpasang).',
    },
    {
        id: 'unattended',
        label: 'Pembaruan keamanan otomatis',
        hint: 'unattended-upgrades hanya untuk paket keamanan (bila terpasang).',
    },
    {
        id: 'swap',
        label: 'Buat swap 2 GB bila belum ada',
        hint: 'Swapfile /swapfile 2G, dilewati otomatis bila sudah ada.',
    },
    {
        id: 'firewalld',
        label: 'Aktifkan Firewalld',
        hint: 'PERINGATAN: zona default firewalld dapat menutup port. Pastikan port SSH/HTTPS panel terbuka di zonanya.',
        danger: true,
    },
    {
        id: 'ssh-password',
        label: 'Nonaktifkan password SSH (kunci saja)',
        hint: 'PERINGATAN: hanya aktifkan bila jalur login kunci SSH kamu sudah terbukti jalan — bisa mengunci akses SSH.',
        danger: true,
    },
];

const selectedItems = ref<string[]>(['ntp', 'fail2ban', 'unattended', 'swap']);
const confirmHardening = ref(false);
const hardeningBusy = ref(false);

const showLog = ref(false);
const logLines = ref<string[]>([]);
const logPre = ref<HTMLPreElement | null>(null);
let logSource: EventSource | null = null;

function closeLogSource() {
    if (logSource) {
        logSource.close();
        logSource = null;
    }
}

function connectLog() {
    closeLogSource();
    logLines.value = [];
    showLog.value = true;
    logSource = new EventSource('/setup/log');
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

async function submitHardening() {
    hardeningBusy.value = true;
    confirmHardening.value = false;
    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';
        const body = new URLSearchParams();
        for (const item of selectedItems.value) {
            body.append('items[]', item);
        }
        const response = await fetch('/setup/hardening', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body,
        });
        const data = (await response.json()) as { started: boolean; message: string };
        if (!data.started) {
            window.alert(data.message);
            return;
        }
        connectLog();
    } catch {
        window.alert('Checklist tidak dapat dimulai.');
    } finally {
        hardeningBusy.value = false;
    }
}
</script>

<template>
    <Head title="Setup" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Setup" subtitle="Instalasi Awal">
        <template v-if="stage === 'admin'">
            <GlassCard title="Selamat Datang — Buat Akun Admin">
                <p class="mb-4 text-xs leading-relaxed text-white/50">
                    Panel ini belum memiliki akun admin. Buat akun administrator pertama untuk mulai menggunakan RustMin
                    di server ini ({{ hostname }}). Akun ini adalah akun panel lokal — passwordnya tersimpan ter-hash di
                    database panel.
                </p>
                <form class="max-w-md space-y-3" @submit.prevent="submitAdmin">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Username admin</span
                        >
                        <input
                            v-model="adminForm.username"
                            type="text"
                            spellcheck="false"
                            autocomplete="username"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Password (minimal {{ passwordMinLength }} karakter)</span
                        >
                        <input
                            v-model="adminForm.password"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Konfirmasi password</span
                        >
                        <input
                            v-model="adminForm.password_confirmation"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <p v-if="errors.username" class="text-xs text-rose-300">{{ errors.username }}</p>
                    <p v-if="errors.password" class="text-xs text-rose-300">{{ errors.password }}</p>
                    <p v-if="errors.password_confirmation" class="text-xs text-rose-300">
                        {{ errors.password_confirmation }}
                    </p>
                    <button
                        type="submit"
                        :disabled="
                            !adminForm.username.trim() || !adminForm.password || !adminForm.password_confirmation
                        "
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Buat admin &amp; lanjutkan →
                    </button>
                </form>
            </GlassCard>
        </template>

        <template v-else-if="stage === 'hardening'">
            <GlassCard title="Checklist Hardening VPS">
                <p class="mb-4 text-xs leading-relaxed text-white/50">
                    Akun admin sudah dibuat. Pilih item hardening awal yang ingin dijalankan sekarang — setiap item
                    bersifat idempotent (dilewati aman bila sudah berjalan) dan dicatat di log langsung.
                </p>
                <div class="space-y-2">
                    <label
                        v-for="item in CHECKLIST"
                        :key="item.id"
                        class="flex cursor-pointer items-start gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4 transition hover:border-white/20"
                    >
                        <input
                            type="checkbox"
                            class="glass-check mt-0.5 shrink-0"
                            :value="item.id"
                            :checked="selectedItems.includes(item.id)"
                            @change="
                                selectedItems = ($event.target as HTMLInputElement).checked
                                    ? [...selectedItems, item.id]
                                    : selectedItems.filter((id) => id !== item.id)
                            "
                        />
                        <span>
                            <span
                                class="block text-sm font-medium"
                                :class="item.danger ? 'text-amber-200' : 'text-white/85'"
                                >{{ item.label }}</span
                            >
                            <span class="mt-0.5 block text-[11px] leading-relaxed text-white/40">{{ item.hint }}</span>
                        </span>
                    </label>
                </div>
                <div class="mt-5 flex flex-wrap justify-between gap-2">
                    <Link
                        href="/"
                        class="text-xs text-white/40 underline-offset-2 transition hover:text-white hover:underline"
                    >
                        Lewati checklist — langsung ke Dashboard
                    </Link>
                    <button
                        type="submit"
                        :disabled="selectedItems.length === 0 || hardeningBusy"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="confirmHardening = true"
                    >
                        Jalankan checklist terpilih…
                    </button>
                </div>
            </GlassCard>
        </template>

        <template v-else>
            <GlassCard title="RustMin Sudah Terpasang">
                <p class="text-xs leading-relaxed text-white/50">
                    Instalasi panel di server ini sudah selesai (akun admin dan checklist awal tercatat). Halaman setup
                    dikunci secara otomatis agar panel tidak dapat diambil alih.
                </p>
                <div class="mt-4 flex flex-wrap gap-2">
                    <Link
                        v-if="user"
                        href="/"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    >
                        Ke Dashboard
                    </Link>
                    <Link
                        v-else
                        href="/login"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    >
                        Ke halaman login
                    </Link>
                    <Link
                        v-if="user"
                        href="/setup?rerun=1"
                        class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    >
                        Jalankan ulang checklist hardening
                    </Link>
                </div>
                <p class="mt-4 text-[11px] leading-relaxed text-white/35">
                    Lupa password admin? Di server jalankan:
                    <span class="font-mono text-white/60"
                        >PANEL_BOOTSTRAP_PASSWORD=baru /opt/rustmin/rustmin panel:set-password &lt;username&gt;</span
                    >
                </p>
            </GlassCard>
        </template>

        <GlassCard v-if="showLog" title="Log: Checklist Hardening">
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
            v-if="confirmHardening"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmHardening = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Jalankan checklist hardening?</h2>
                <ul class="mt-2 list-disc space-y-1 pl-5 text-sm text-white/60">
                    <li v-for="item in CHECKLIST.filter((c) => selectedItems.includes(c.id))" :key="item.id">
                        {{ item.label }}
                    </li>
                </ul>
                <p v-if="selectedItems.includes('ssh-password')" class="mt-2 text-sm text-amber-200/80">
                    Password SSH akan dimatikan — pastikan login kunci SSH kamu sudah berfungsi sebelum melanjutkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmHardening = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitHardening"
                    >
                        Jalankan checklist
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
