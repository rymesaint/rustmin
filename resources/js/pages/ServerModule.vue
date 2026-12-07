<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface ConfigFile {
    path: string;
    label: string;
}

interface ModuleDef {
    id: string;
    label: string;
    unit: string;
    package: string;
    installed: boolean;
    version: string;
    active: boolean;
    status: string;
    files: ConfigFile[];
    supports_vhost: boolean;
}

interface Props {
    user: string;
    hostname: string;
    module: ModuleDef;
    setupLogExists?: boolean;
    selected_file: string;
    file_exists: boolean;
    content: string;
    convert_targets?: ConvertTargetModule[];
}

interface ConvertTargetModule {
    id: string;
    label: string;
    files: ConfigFile[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const content = ref(props.content);
const selectedFile = ref(props.selected_file);

watch(
    () => [props.selected_file, props.content] as const,
    ([path, value]) => {
        selectedFile.value = path;
        content.value = value;
    },
);

const fileOptions = computed(() => props.module.files.map((file) => ({ value: file.path, label: file.label })));

const testing = ref(false);

function testConfig() {
    testing.value = true;
    router.post(
        `/servers/${props.module.id}/test-config`,
        { path: selectedFile.value },
        {
            preserveScroll: true,
            onFinish: () => {
                testing.value = false;
            },
        },
    );
}

function selectFile(path: string) {
    router.get(`/servers/${props.module.id}`, { file: path }, { preserveState: true, preserveScroll: true });
}

const confirmSave = ref(false);
const confirmVhost = ref(false);
const saving = ref(false);

function save() {
    saving.value = true;
    router.post(
        '/servers/config',
        { path: selectedFile.value, content: content.value },
        {
            preserveScroll: true,
            onFinish: () => {
                saving.value = false;
                confirmSave.value = false;
            },
        },
    );
}

const vhostForm = useForm({
    server_name: '',
    kind: 'proxy',
    target: '',
});

const kindOptions = computed(() => {
    if (props.module.id === 'bind') {
        return [{ value: 'zone', label: 'Zone DNS' }];
    }

    return [
        { value: 'proxy', label: 'Reverse proxy ke port lokal' },
        { value: 'static', label: 'Static (document root)' },
        { value: 'php', label: 'PHP-FPM (document root)' },
    ];
});

const targetLabel = computed(() => {
    if (props.module.id === 'bind') {
        return 'Email admin zone (opsional)';
    }

    return vhostForm.kind === 'proxy' ? 'Port lokal tujuan' : 'Document root';
});

const targetPlaceholder = computed(() => {
    if (props.module.id === 'bind') {
        return 'admin@contoh.co.id (kosongkan untuk hostmaster)';
    }

    return vhostForm.kind === 'proxy' ? '8080' : '/var/www/contoh';
});

function submitVhost() {
    vhostForm.post(`/servers/${props.module.id}/create-vhost`, {
        preserveScroll: true,
        onSuccess: () => {
            confirmVhost.value = false;
            vhostForm.reset('server_name', 'target');
        },
    });
}

function serviceControl(action: string) {
    if (!props.module.unit) {
        return;
    }

    const message =
        action === 'stop'
            ? `Stop layanan "${props.module.unit}"? Layanan terkait mungkin berhenti merespons.`
            : `${capitalize(action)} layanan "${props.module.unit}"?`;

    if (!window.confirm(message)) {
        return;
    }

    router.post(`/services/${props.module.unit}/control`, { action });
}

const showSetup = ref(false);
const setupLines = ref<string[]>([]);
const setupBusy = ref(false);
const setupDone = ref(false);
const setupPre = ref<HTMLPreElement | null>(null);
let setupSource: EventSource | null = null;

function closeSetupSource() {
    if (setupSource) {
        setupSource.close();
        setupSource = null;
    }
}

function connectSetupLog() {
    closeSetupSource();
    setupLines.value = [];
    setupDone.value = false;

    setupSource = new EventSource(`/servers/${props.module.id}/setup-log`);

    setupSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;

        if (data === '</stream>') {
            closeSetupSource();
            setupDone.value = true;
            setTimeout(() => router.reload(), 800);
            return;
        }

        setupLines.value.push(data);

        if (setupLines.value.length > 1000) {
            setupLines.value.splice(0, setupLines.value.length - 1000);
        }

        nextTick(() => {
            if (setupPre.value) {
                setupPre.value.scrollTop = setupPre.value.scrollHeight;
            }
        });
    });
}

async function startSetup() {
    setupBusy.value = true;

    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const response = await fetch(`/servers/${props.module.id}/setup`, {
            method: 'POST',
            headers: { 'X-XSRF-TOKEN': token, Accept: 'application/json' },
        });
        const data = (await response.json()) as { started: boolean; message: string };

        if (!data.started) {
            window.alert(data.message);
            return;
        }

        showSetup.value = true;
        connectSetupLog();
    } catch {
        window.alert('Instalasi tidak dapat dimulai.');
    } finally {
        setupBusy.value = false;
    }
}

function viewSetupLog() {
    showSetup.value = true;
    connectSetupLog();
}

function closeSetup() {
    closeSetupSource();
    showSetup.value = false;
}

onUnmounted(closeSetupSource);

const isWebserver = computed(() => ['apache', 'nginx', 'caddy'].includes(props.module.id));

const formatOptions = [
    { value: 'apache', label: 'Apache' },
    { value: 'nginx', label: 'Nginx' },
    { value: 'caddy', label: 'Caddy' },
];

const convertFrom = ref(isWebserver.value ? props.module.id : 'nginx');
const convertTo = ref(props.module.id === 'caddy' ? 'nginx' : 'caddy');
const convertSource = ref(props.content);

const targetOptions = computed(
    () => props.convert_targets?.find((target) => target.id === convertTo.value)?.files ?? [],
);
const convertTargetPath = ref('');

function pickTargetPath() {
    const files = targetOptions.value;
    convertTargetPath.value = files.find((file) => file.path.includes('sites-available'))?.path ?? files[0]?.path ?? '';
}

watch(convertTo, pickTargetPath);
pickTargetPath();

const converted = ref('');
const convertNotes = ref<string[]>([]);
const convertError = ref('');
const convertMessage = ref('');
const converting = ref(false);
const applying = ref(false);
const confirmConvert = ref(false);

watch([convertFrom, convertTo], () => {
    converted.value = '';
    convertNotes.value = [];
    convertError.value = '';
    convertMessage.value = '';
});

watch(
    () => props.module.id,
    (id) => {
        if (['apache', 'nginx', 'caddy'].includes(id)) {
            convertFrom.value = id;
            convertTo.value = id === 'caddy' ? 'nginx' : 'caddy';
            convertSource.value = props.content;
        }
    },
);

function swapFormats() {
    const previous = convertFrom.value;
    convertFrom.value = convertTo.value;
    convertTo.value = previous;
}

function useEditorContent() {
    convertSource.value = content.value;
}

function xsrfToken(): string {
    const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));

    return tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';
}

async function postConvertJson(url: string, body: Record<string, unknown>): Promise<Record<string, unknown>> {
    const response = await fetch(url, {
        method: 'POST',
        headers: { 'X-XSRF-TOKEN': xsrfToken(), 'Content-Type': 'application/json', Accept: 'application/json' },
        body: JSON.stringify(body),
    });

    return (await response.json()) as Record<string, unknown>;
}

async function previewConvert() {
    converting.value = true;
    convertError.value = '';
    convertMessage.value = '';

    try {
        const data = await postConvertJson('/webserver-convert/preview', {
            from_format: convertFrom.value,
            to_format: convertTo.value,
            content: convertSource.value,
        });

        if (data.ok === true) {
            converted.value = typeof data.converted === 'string' ? data.converted : '';
            convertNotes.value = Array.isArray(data.notes) ? (data.notes as string[]) : [];
        } else {
            converted.value = '';
            convertNotes.value = [];
            convertError.value = typeof data.error === 'string' ? data.error : 'Konversi gagal.';
        }
    } catch {
        convertError.value = 'Konversi gagal. Coba lagi.';
    } finally {
        converting.value = false;
    }
}

async function applyConvert() {
    applying.value = true;
    convertError.value = '';

    try {
        const data = await postConvertJson('/webserver-convert/apply', {
            from_format: convertFrom.value,
            to_format: convertTo.value,
            content: convertSource.value,
            target_path: convertTargetPath.value,
            confirm: true,
        });

        if (data.ok === true) {
            convertMessage.value = typeof data.message === 'string' ? data.message : 'Konversi diterapkan.';
            confirmConvert.value = false;
        } else {
            convertError.value = typeof data.message === 'string' ? data.message : 'Penerapan konversi gagal.';
        }
    } catch {
        convertError.value = 'Penerapan konversi gagal. Coba lagi.';
    } finally {
        applying.value = false;
    }
}

async function copyConverted() {
    try {
        await navigator.clipboard.writeText(converted.value);
    } catch {
        // Papan klip tidak tersedia; pengguna dapat menyalin manual dari pratinjau.
    }
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}
</script>

<template>
    <Head :title="module.label" />

    <AppLayout :user="props.user" :hostname="props.hostname" :title="module.label" subtitle="Server Modules">
        <GlassCard :title="module.label">
            <template #actions>
                <span
                    class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px]"
                    :class="
                        !module.installed
                            ? 'border border-white/15 bg-white/5 text-white/40'
                            : module.active
                              ? 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                              : 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                    "
                >
                    <span
                        class="h-1.5 w-1.5 rounded-full"
                        :class="module.active ? 'bg-emerald-400' : module.installed ? 'bg-amber-400' : 'bg-white/25'"
                    />
                    {{ !module.installed ? 'Belum Setup' : module.status }}
                </span>
            </template>

            <dl class="grid gap-3 text-sm sm:grid-cols-3">
                <div class="rounded-xl px-2 py-1">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Unit</dt>
                    <dd class="mt-1 font-mono text-xs text-white/80">{{ module.unit || '—' }}</dd>
                </div>
                <div class="rounded-xl px-2 py-1">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Paket</dt>
                    <dd class="mt-1 font-mono text-xs text-white/80">
                        {{ module.package }}<span v-if="module.version"> · {{ module.version }}</span>
                    </dd>
                </div>
                <div class="rounded-xl px-2 py-1">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">File konfigurasi</dt>
                    <dd class="mt-1 font-mono text-xs text-white/80">{{ module.files.length }}</dd>
                </div>
            </dl>

            <div v-if="module.unit" class="mt-3 flex flex-wrap gap-1.5 px-2">
                <button
                    v-if="!module.active"
                    type="button"
                    class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                    @click="serviceControl('start')"
                >
                    Start
                </button>
                <button
                    v-if="module.active"
                    type="button"
                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                    @click="serviceControl('stop')"
                >
                    Stop
                </button>
                <button
                    type="button"
                    class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                    @click="serviceControl('restart')"
                >
                    Restart
                </button>
                <button
                    type="button"
                    class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                    @click="serviceControl('reload')"
                >
                    Reload
                </button>
            </div>
        </GlassCard>

        <GlassCard v-if="!module.installed" title="Belum Setup">
            <p class="text-sm leading-relaxed text-white/50">
                Modul ini belum terpasang di server. Setup akan memasang paket
                <span class="font-mono text-white/80">{{ module.package }}</span> melalui apt dan menampilkan progresnya
                langsung. Bila paket tidak tersedia di repositori, log instalasi akan menunjukkannya.
            </p>
            <div class="mt-4 flex flex-wrap gap-2">
                <button
                    type="button"
                    :disabled="setupBusy"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    @click="startSetup"
                >
                    {{ setupBusy ? 'Memulai…' : 'Setup / Install' }}
                </button>
                <button
                    v-if="setupLogExists"
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="viewSetupLog"
                >
                    Lihat log instalasi
                </button>
            </div>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-[320px_1fr]">
            <GlassCard title="File Konfigurasi">
                <SearchableSelect
                    :model-value="selectedFile"
                    :options="fileOptions"
                    placeholder="Cari file konfigurasi…"
                    class="mb-3"
                    @update:model-value="selectFile"
                />
                <ul class="space-y-1">
                    <li v-for="file in module.files" :key="file.path">
                        <button
                            type="button"
                            class="w-full rounded-xl px-3 py-2.5 text-left transition"
                            :class="
                                file.path === selectedFile
                                    ? 'border border-white/10 bg-white/10 text-white'
                                    : 'border border-transparent text-white/60 hover:bg-white/5 hover:text-white'
                            "
                            @click="selectFile(file.path)"
                        >
                            <span class="block truncate text-xs font-medium">{{ file.label }}</span>
                            <span class="mt-0.5 block truncate font-mono text-[11px] text-white/30">{{
                                file.path
                            }}</span>
                        </button>
                    </li>
                    <li v-if="module.files.length === 0" class="px-2 py-3 text-sm text-white/30">
                        Tidak ada file konfigurasi yang ditemukan.
                    </li>
                </ul>
            </GlassCard>

            <GlassCard :title="selectedFile || 'Tidak ada pilihan'">
                <template v-if="selectedFile" #actions>
                    <span class="font-mono text-[11px] text-white/30">{{ file_exists ? 'ada' : 'belum ada' }}</span>
                </template>
                <template v-if="selectedFile">
                    <textarea v-model="content" rows="24" spellcheck="false" class="glass-editor resize-y" />
                    <div class="mt-4 flex items-center justify-between gap-3">
                        <p class="text-xs text-white/30">
                            Tersimpan hanya bila lolos validasi layanan terkait; backup lama disimpan otomatis.
                        </p>
                        <div class="flex shrink-0 flex-wrap gap-2">
                            <button
                                type="button"
                                :disabled="testing || !file_exists"
                                :title="
                                    file_exists ? 'Uji konfigurasi saat ini tanpa mengubah apa pun' : 'File belum ada'
                                "
                                class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                                @click="testConfig"
                            >
                                {{ testing ? 'Menguji…' : 'Tes konfigurasi' }}
                            </button>
                            <button
                                type="button"
                                class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                                @click="confirmSave = true"
                            >
                                Simpan konfigurasi
                            </button>
                        </div>
                    </div>
                </template>
                <p v-else class="text-sm text-white/30">Pilih file konfigurasi di daftar kiri.</p>
            </GlassCard>
        </div>

        <GlassCard v-if="isWebserver" title="Konversi Webserver (Apache / Nginx / Caddy)">
            <p class="text-sm leading-relaxed text-white/50">
                Konversi otomatis antar-format untuk server name, port/listen, document root, index, reverse proxy,
                soket PHP-FPM, redirect sederhana, <span class="font-mono text-white/70">try_files</span>, header
                respons (termasuk blok CORS preflight <span class="font-mono text-white/70">OPTIONS</span> →
                <span class="font-mono text-white/70">204</span>), access log, dan sertifikat SSL. Direktif kompleks
                (RewriteRule, location regex, dan sebagainya) ditandai
                <span class="font-mono text-white/70"># NOTE(RustMin)</span> pada hasil dan daftar catatan parser —
                periksa manual sebelum menerapkan.
            </p>

            <div class="mt-4 grid items-end gap-2 sm:grid-cols-[1fr_auto_1fr]">
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">Dari</span>
                    <select v-model="convertFrom" class="glass-input text-xs">
                        <option v-for="option in formatOptions" :key="option.value" :value="option.value">
                            {{ option.label }}
                        </option>
                    </select>
                </label>
                <button
                    type="button"
                    title="Tukar format asal dan tujuan"
                    class="rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="swapFormats"
                >
                    ⇄
                </button>
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">Ke</span>
                    <select v-model="convertTo" class="glass-input text-xs">
                        <option v-for="option in formatOptions" :key="option.value" :value="option.value">
                            {{ option.label }}
                        </option>
                    </select>
                </label>
            </div>

            <label class="mt-4 block">
                <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                    Konfigurasi sumber
                </span>
                <textarea v-model="convertSource" rows="10" spellcheck="false" class="glass-editor resize-y" />
            </label>

            <div class="mt-3 flex flex-wrap items-center gap-2">
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="useEditorContent"
                >
                    Gunakan isi editor saat ini
                </button>
                <button
                    type="button"
                    :disabled="converting"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    @click="previewConvert"
                >
                    {{ converting ? 'Mengonversi…' : 'Konversi & pratinjau' }}
                </button>
            </div>

            <p v-if="convertError" class="mt-3 text-xs text-rose-300">{{ convertError }}</p>
            <p v-if="convertMessage" class="mt-3 text-xs text-emerald-300">{{ convertMessage }}</p>

            <div
                v-if="convertNotes.length > 0"
                class="mt-4 rounded-xl border border-amber-400/20 bg-amber-400/5 px-3 py-2.5"
            >
                <p class="text-xs font-medium text-amber-200">Catatan parser</p>
                <ul class="mt-1.5 list-disc space-y-0.5 pl-4 text-xs text-amber-100/70">
                    <li v-for="(note, index) in convertNotes" :key="index">{{ note }}</li>
                </ul>
            </div>

            <div v-if="converted" class="mt-4">
                <div class="mb-1.5 flex items-center justify-between">
                    <span class="text-xs font-medium uppercase tracking-wider text-white/50">
                        Hasil ({{ formatOptions.find((option) => option.value === convertTo)?.label }})
                    </span>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] text-white/60 transition hover:border-white/20 hover:text-white"
                        @click="copyConverted"
                    >
                        Salin hasil
                    </button>
                </div>
                <textarea v-model="converted" rows="12" spellcheck="false" readonly class="glass-editor resize-y" />

                <div class="mt-3 grid items-end gap-2 sm:grid-cols-[1fr_auto]">
                    <label class="block">
                        <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                            Simpan ke file konfigurasi
                        </span>
                        <select v-model="convertTargetPath" class="glass-input font-mono text-xs">
                            <option v-for="file in targetOptions" :key="file.path" :value="file.path">
                                {{ file.label }} — {{ file.path }}
                            </option>
                        </select>
                        <span v-if="targetOptions.length === 0" class="mt-1.5 block text-xs text-white/40">
                            Tidak ada file konfigurasi tujuan yang ditemukan untuk format ini.
                        </span>
                    </label>
                    <button
                        type="button"
                        :disabled="!convertTargetPath"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-40"
                        @click="confirmConvert = true"
                    >
                        Terapkan ke file tujuan…
                    </button>
                </div>
            </div>
        </GlassCard>

        <GlassCard v-if="module.supports_vhost" :title="module.id === 'bind' ? 'Buat Zone Baru' : 'Buat Vhost Baru'">
            <form class="grid gap-4 sm:grid-cols-3" @submit.prevent="confirmVhost = true">
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                        {{ module.id === 'bind' ? 'Domain zone' : 'Server name' }}
                    </span>
                    <input
                        v-model="vhostForm.server_name"
                        type="text"
                        required
                        placeholder="contoh.co.id"
                        class="glass-input font-mono text-xs"
                    />
                    <p v-if="vhostForm.errors.server_name" class="mt-1.5 text-xs text-rose-300">
                        {{ vhostForm.errors.server_name }}
                    </p>
                </label>
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">Jenis</span>
                    <select v-model="vhostForm.kind" class="glass-input text-xs">
                        <option v-for="option in kindOptions" :key="option.value" :value="option.value">
                            {{ option.label }}
                        </option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">{{
                        targetLabel
                    }}</span>
                    <input
                        v-model="vhostForm.target"
                        type="text"
                        :required="module.id !== 'bind'"
                        :placeholder="targetPlaceholder"
                        class="glass-input font-mono text-xs"
                    />
                    <p v-if="vhostForm.errors.target" class="mt-1.5 text-xs text-rose-300">
                        {{ vhostForm.errors.target }}
                    </p>
                </label>
                <div class="sm:col-span-3">
                    <button
                        type="submit"
                        :disabled="vhostForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        {{ module.id === 'bind' ? 'Buat zone' : 'Buat vhost' }}
                    </button>
                </div>
            </form>
        </GlassCard>

        <div
            v-if="confirmSave"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSave = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan konfigurasi?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    File <span class="break-all font-mono text-white/80">{{ selectedFile }}</span> akan disimpan,
                    divalidasi, dan layanan terkait dimuat ulang. Bila validasi gagal, perubahan dibatalkan otomatis.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSave = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="saving"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="save"
                    >
                        {{ saving ? 'Menyimpan…' : 'Simpan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmVhost"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmVhost = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ module.id === 'bind' ? 'Buat zone?' : 'Buat vhost?' }}</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    <span class="font-mono text-white/80">{{ vhostForm.server_name }}</span> akan dibuat dan divalidasi
                    sebelum layanan dimuat ulang.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmVhost = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="vhostForm.processing"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitVhost"
                    >
                        {{ vhostForm.processing ? 'Membuat…' : module.id === 'bind' ? 'Buat zone' : 'Buat vhost' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmConvert"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmConvert = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan hasil konversi?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Konversi <span class="font-mono text-white/80">{{ convertFrom }} → {{ convertTo }}</span> akan
                    disimpan ke <span class="break-all font-mono text-white/80">{{ convertTargetPath }}</span>,
                    divalidasi, dan layanan terkait dimuat ulang. Backup konfigurasi lama disimpan otomatis; bila
                    validasi gagal, perubahan dibatalkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmConvert = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="applying"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="applyConvert"
                    >
                        {{ applying ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="showSetup"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="closeSetup"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">Instalasi {{ module.package }}</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="closeSetup"
                    >
                        Tutup
                    </button>
                </div>
                <p class="mt-1 text-xs text-white/40">
                    {{ setupDone ? 'Instalasi selesai. Halaman dimuat ulang.' : 'Progres langsung dari apt…' }}
                </p>
                <pre
                    ref="setupPre"
                    class="glass-scroll mt-3 min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                    >{{ setupLines.join('\n') || 'Menunggu output…' }}</pre>
            </section>
        </div>
    </AppLayout>
</template>
