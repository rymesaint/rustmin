<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface PanelProps {
    server_host: string;
    server_port: string;
    app_url: string;
    log_level: string;
    session_lifetime: string;
}

interface TotpUser {
    username: string;
    enabled: boolean;
}

interface VhostProps {
    cert_path: string;
    cert_expiry: string;
    protocols: string[];
    max_body: string;
    server_name: string;
}

interface Props {
    user: string;
    hostname: string;
    panel: PanelProps;
    webmin_url: string;
    ip_allowlist: string[];
    password_min_length: number;
    require_current_password: boolean;
    require_2fa: boolean;
    totp_users: TotpUser[];
    vhost: VhostProps;
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const ipForm = useForm({ entry: '' });

function addIp() {
    ipForm.post('/settings/ip/add', {
        preserveScroll: true,
        onSuccess: () => ipForm.reset('entry'),
    });
}

function removeIp(entry: string) {
    if (!window.confirm(`Hapus ${entry} dari allowlist?`)) {
        return;
    }

    router.post('/settings/ip/remove', { entry }, { preserveScroll: true });
}

const policyForm = useForm({
    min_length: props.password_min_length,
    require_current: props.require_current_password ? '1' : '0',
});

function savePolicy() {
    policyForm.post('/settings/password-policy', { preserveScroll: true });
}

const twoFactorForm = useForm({ enabled: props.require_2fa ? '1' : '0' });

function saveTwoFactor() {
    const enabled = twoFactorForm.enabled === '1';

    if (
        enabled &&
        !window.confirm(
            'Wajibkan 2FA untuk semua login? Akun tanpa TOTP aktif akan ditolak saat login. Pastikan akun kamu sendiri sudah mengaktifkan TOTP.',
        )
    ) {
        return;
    }

    twoFactorForm.post('/settings/two-factor', { preserveScroll: true });
}

const logForm = useForm({ key: 'LOG_LEVEL', value: props.panel.log_level });

function saveLogLevel() {
    if (!window.confirm('Terapkan level log ini? Panel akan restart.')) {
        return;
    }

    logForm.post('/settings/env', { preserveScroll: true });
}

const sessionForm = useForm({ key: 'SESSION_LIFETIME', value: props.panel.session_lifetime });

function saveSession() {
    if (!window.confirm('Terapkan masa sesi ini? Panel akan restart dan sesi berakhir.')) {
        return;
    }

    sessionForm.post('/settings/env', { preserveScroll: true });
}

const appUrlForm = useForm({ key: 'APP_URL', value: props.panel.app_url });

function saveAppUrl() {
    if (!window.confirm('Terapkan URL aplikasi ini? Panel akan restart. Pastikan URL benar-benar mengarah ke panel.')) {
        return;
    }

    appUrlForm.post('/settings/env', { preserveScroll: true });
}

const portForm = useForm({ port: Number(props.panel.server_port) });
const confirmPort = ref(false);

function submitPort() {
    portForm.post('/settings/port', {
        preserveScroll: true,
        onSuccess: () => {
            confirmPort.value = false;
        },
    });
}

const tls12 = ref(props.vhost.protocols.includes('TLSv1.2'));
const tls13 = ref(props.vhost.protocols.includes('TLSv1.3'));
const tlsForm = useForm({ protocols: '' });

function saveTls() {
    const protocols = [tls12.value ? 'TLSv1.2' : '', tls13.value ? 'TLSv1.3' : ''].filter(Boolean).join(' ');
    tlsForm.protocols = protocols;

    if (!protocols) {
        return;
    }

    if (!window.confirm('Terapkan protokol TLS ini? Nginx akan dimuat ulang.')) {
        return;
    }

    tlsForm.post('/settings/tls', { preserveScroll: true });
}

const vhostForm = useForm({ max_body: props.vhost.max_body || '10m' });

function saveVhost() {
    if (!window.confirm('Terapkan ukuran body maksimum ini? Nginx akan dimuat ulang.')) {
        return;
    }

    vhostForm.post('/settings/vhost', { preserveScroll: true });
}

function infoRow(label: string, value: string) {
    return { label, value };
}

const portInfo = [
    infoRow('Listen', `${props.panel.server_host}:${props.panel.server_port}`),
    infoRow('URL panel', props.panel.app_url),
    infoRow('Upstream login', props.webmin_url),
];
</script>

<template>
    <Head title="Pengaturan" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Pengaturan" subtitle="Konfigurasi">
        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="IP Access Control">
                <p class="text-xs leading-relaxed text-white/40">
                    Kosong berarti semua alamat boleh. Isi dengan IP atau CIDR per baris, misalnya
                    <span class="font-mono text-white/60">203.0.113.8</span> atau
                    <span class="font-mono text-white/60">203.0.113.0/24</span>.
                </p>
                <div v-if="ip_allowlist.length > 0" class="mt-3 flex flex-wrap gap-1.5">
                    <span
                        v-for="entry in ip_allowlist"
                        :key="entry"
                        class="inline-flex items-center gap-1.5 rounded-md border border-white/10 bg-white/5 px-2 py-1 font-mono text-[11px] text-white/70"
                    >
                        {{ entry }}
                        <button type="button" class="text-rose-300 hover:text-rose-200" @click="removeIp(entry)">
                            ×
                        </button>
                    </span>
                </div>
                <p v-else class="mt-3 text-xs text-white/30">(tidak ada batasan)</p>

                <form class="mt-4 flex gap-2" @submit.prevent="addIp">
                    <input
                        v-model="ipForm.entry"
                        type="text"
                        required
                        placeholder="203.0.113.8 atau 203.0.113.0/24"
                        class="glass-input flex-1 font-mono text-xs"
                    />
                    <button
                        type="submit"
                        :disabled="ipForm.processing"
                        class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Tambah
                    </button>
                </form>
                <p v-if="ipForm.errors.entry" class="mt-2 text-xs text-rose-300">{{ ipForm.errors.entry }}</p>
                <p class="mt-2 text-[11px] text-white/30">
                    IP yang diperiksa adalah IP klien yang diteruskan nginx (CF-Connecting-IP bila lewat Cloudflare).
                </p>
            </GlassCard>

            <GlassCard title="Ports and Addresses">
                <dl class="space-y-1 text-sm">
                    <div
                        v-for="row in portInfo"
                        :key="row.label"
                        class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]"
                    >
                        <dt class="text-white/40">{{ row.label }}</dt>
                        <dd class="truncate font-mono text-xs text-white/80">{{ row.value }}</dd>
                    </div>
                </dl>

                <form class="mt-4 flex items-end gap-2" @submit.prevent="confirmPort = true">
                    <label class="block">
                        <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                            Port panel baru
                        </span>
                        <input
                            v-model.number="portForm.port"
                            type="number"
                            min="1025"
                            max="65535"
                            required
                            class="glass-input w-36 font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="portForm.processing"
                        class="rounded-xl bg-gradient-to-r from-rose-500 to-amber-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Ubah port
                    </button>
                </form>
                <p v-if="portForm.errors.port" class="mt-2 text-xs text-rose-300">{{ portForm.errors.port }}</p>
                <p class="mt-2 text-[11px] leading-relaxed text-white/30">
                    Port 8443 (panel sistem) tidak boleh dipakai. Perubahan memperbarui proxy nginx dan me-restart
                    panel; backup konfigurasi lama disimpan otomatis.
                </p>

                <form class="mt-4 flex items-end gap-2" @submit.prevent="saveAppUrl">
                    <label class="block flex-1">
                        <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            >URL aplikasi</span
                        >
                        <input v-model="appUrlForm.value" type="url" required class="glass-input font-mono text-xs" />
                    </label>
                    <button
                        type="submit"
                        :disabled="appUrlForm.processing"
                        class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:opacity-60"
                    >
                        Simpan URL
                    </button>
                </form>
                <p v-if="appUrlForm.errors.value" class="mt-2 text-xs text-rose-300">{{ appUrlForm.errors.value }}</p>
            </GlassCard>

            <GlassCard title="Logging">
                <div class="flex flex-wrap items-end gap-3">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Level log panel</span
                        >
                        <select v-model="logForm.value" class="glass-input w-40 font-mono text-xs">
                            <option value="error">error</option>
                            <option value="warn">warn</option>
                            <option value="info">info</option>
                            <option value="debug">debug</option>
                            <option value="trace">trace</option>
                        </select>
                    </label>
                    <button
                        type="button"
                        :disabled="logForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="saveLogLevel"
                    >
                        Terapkan level log
                    </button>
                </div>
                <p v-if="logForm.errors.value" class="mt-2 text-xs text-rose-300">{{ logForm.errors.value }}</p>
                <p class="mt-3 text-xs leading-relaxed text-white/30">
                    Log aplikasi masuk ke journald. Lihat lewat System Log dengan unit
                    <span class="font-mono text-white/50">server-panel</span>. Perubahan level me-restart panel.
                </p>
            </GlassCard>

            <GlassCard title="Authentication">
                <form class="space-y-4" @submit.prevent>
                    <label class="block">
                        <span class="text-sm font-medium text-white/80">Panjang minimal password baru</span>
                        <input
                            v-model.number="policyForm.min_length"
                            type="number"
                            min="6"
                            max="64"
                            class="glass-input mt-2 w-32 font-mono text-xs"
                        />
                    </label>
                    <label class="flex cursor-pointer items-center gap-2 text-xs text-white/60">
                        <input
                            v-model="policyForm.require_current"
                            type="checkbox"
                            true-value="1"
                            false-value="0"
                            class="glass-check"
                        />
                        Wajibkan password saat ini saat ganti password sendiri
                    </label>
                    <button
                        type="button"
                        :disabled="policyForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="savePolicy"
                    >
                        Simpan kebijakan
                    </button>
                    <p v-if="policyForm.errors.min_length" class="text-xs text-rose-300">
                        {{ policyForm.errors.min_length }}
                    </p>
                </form>

                <form
                    class="mt-5 flex flex-wrap items-end gap-3 border-t border-white/10 pt-5"
                    @submit.prevent="saveSession"
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Masa sesi (menit)</span
                        >
                        <input
                            v-model="sessionForm.value"
                            type="number"
                            min="5"
                            max="10080"
                            required
                            class="glass-input w-36 font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="sessionForm.processing"
                        class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:opacity-60"
                    >
                        Terapkan masa sesi
                    </button>
                    <p v-if="sessionForm.errors.value" class="w-full text-xs text-rose-300">
                        {{ sessionForm.errors.value }}
                    </p>
                </form>
            </GlassCard>

            <GlassCard title="Two Factor Authentication">
                <form class="flex flex-wrap items-center gap-3" @submit.prevent="saveTwoFactor">
                    <label class="flex cursor-pointer items-center gap-2 text-sm text-white/70">
                        <input
                            v-model="twoFactorForm.enabled"
                            type="checkbox"
                            true-value="1"
                            false-value="0"
                            class="glass-check"
                        />
                        Wajibkan 2FA untuk semua login
                    </label>
                    <button
                        type="submit"
                        :disabled="twoFactorForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Simpan
                    </button>
                </form>
                <p v-if="twoFactorForm.errors.enabled" class="mt-2 text-xs text-rose-300">
                    {{ twoFactorForm.errors.enabled }}
                </p>

                <ul class="mt-4 divide-y divide-white/5 text-xs">
                    <li
                        v-for="entry in totp_users"
                        :key="entry.username"
                        class="flex items-center justify-between px-2 py-2.5"
                    >
                        <span class="font-mono text-white/70">{{ entry.username }}</span>
                        <span
                            class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                            :class="
                                entry.enabled
                                    ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                    : 'border border-white/15 bg-white/5 text-white/40'
                            "
                        >
                            {{ entry.enabled ? 'TOTP aktif' : 'tanpa TOTP' }}
                        </span>
                    </li>
                </ul>
                <p class="mt-2 text-[11px] leading-relaxed text-white/30">
                    Status TOTP dibaca dari akun server. Pengguna mengaktifkan TOTP dari panel sistem akunnya.
                </p>
            </GlassCard>

            <GlassCard title="SSL Encryption">
                <dl class="space-y-1 text-sm">
                    <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2">
                        <dt class="text-white/40">Sertifikat</dt>
                        <dd class="truncate font-mono text-xs text-white/70">{{ vhost.cert_path || '—' }}</dd>
                    </div>
                    <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2">
                        <dt class="text-white/40">Berlaku sampai</dt>
                        <dd class="text-right font-mono text-xs text-white/70">{{ vhost.cert_expiry || '—' }}</dd>
                    </div>
                </dl>

                <div class="mt-4 flex flex-wrap items-center gap-4">
                    <label class="flex cursor-pointer items-center gap-2 text-sm text-white/70">
                        <input v-model="tls12" type="checkbox" class="glass-check" />
                        TLSv1.2
                    </label>
                    <label class="flex cursor-pointer items-center gap-2 text-sm text-white/70">
                        <input v-model="tls13" type="checkbox" class="glass-check" />
                        TLSv1.3
                    </label>
                    <button
                        type="button"
                        :disabled="tlsForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="saveTls"
                    >
                        Terapkan TLS
                    </button>
                </div>
                <p v-if="tlsForm.errors.protocols" class="mt-2 text-xs text-rose-300">{{ tlsForm.errors.protocols }}</p>
                <p class="mt-2 text-[11px] text-white/30">
                    Perubahan hanya memengaruhi vhost panel ini dan memuat ulang nginx.
                </p>
            </GlassCard>

            <GlassCard title="Web Server Options">
                <dl class="space-y-1 text-sm">
                    <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2">
                        <dt class="text-white/40">Server name</dt>
                        <dd class="font-mono text-xs text-white/70">{{ vhost.server_name || '—' }}</dd>
                    </div>
                    <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2">
                        <dt class="text-white/40">Body maksimum saat ini</dt>
                        <dd class="font-mono text-xs text-white/70">{{ vhost.max_body || 'default nginx' }}</dd>
                    </div>
                </dl>

                <form class="mt-4 flex flex-wrap items-end gap-2" @submit.prevent="saveVhost">
                    <label class="block">
                        <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                            client_max_body_size
                        </span>
                        <input
                            v-model="vhostForm.max_body"
                            type="text"
                            required
                            placeholder="10m"
                            class="glass-input w-36 font-mono text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="vhostForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Terapkan
                    </button>
                </form>
                <p v-if="vhostForm.errors.max_body" class="mt-2 text-xs text-rose-300">
                    {{ vhostForm.errors.max_body }}
                </p>
            </GlassCard>
        </div>

        <div
            v-if="confirmPort"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmPort = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ubah port panel?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Port panel akan berubah dari <span class="font-mono text-white/80">{{ panel.server_port }}</span> ke
                    <span class="font-mono text-white/80">{{ portForm.port }}</span>. Proxy nginx ikut diperbarui dan
                    panel restart. Backup konfigurasi lama disimpan otomatis. Port 8443 (panel sistem) tidak dipakai.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmPort = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="portForm.processing"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitPort"
                    >
                        {{ portForm.processing ? 'Menerapkan…' : 'Ubah port' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
