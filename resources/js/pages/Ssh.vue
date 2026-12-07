<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface SettingDef {
    directive: string;
    label: string;
    section: string;
    options: string[];
    kind: string;
}

interface SshKey {
    line: number;
    fingerprint: string;
    kind: string;
    comment: string;
}

interface HostKey {
    name: string;
    bits: string;
    fingerprint: string;
    kind: string;
}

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
    module: ModuleDef | null;
    schema: SettingDef[];
    effective: Record<string, string>;
    users: string[];
    keyUser: string;
    keys: SshKey[];
    hostKeys: HostKey[];
    configFiles: ConfigFile[];
    selectedFile: string;
    fileExists: boolean;
    content: string;
}

const props = defineProps<Props>();
const page = usePage();

const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const SECTIONS = ['Authentication', 'Networking', 'Access Control', 'Misc Options'];

type SshTab = 'authentication' | 'networking' | 'access' | 'misc' | 'client' | 'userkeys' | 'hostkeys' | 'configfiles';

const TABS: { id: SshTab; label: string }[] = [
    { id: 'authentication', label: 'Authentication' },
    { id: 'networking', label: 'Networking' },
    { id: 'access', label: 'Access Control' },
    { id: 'misc', label: 'Misc Options' },
    { id: 'client', label: 'Client Host Options' },
    { id: 'userkeys', label: 'User SSH Keys' },
    { id: 'hostkeys', label: 'Host SSH Keys' },
    { id: 'configfiles', label: 'Edit Config Files' },
];

const SECTION_TABS: Record<string, SshTab> = {
    Authentication: 'authentication',
    Networking: 'networking',
    'Access Control': 'access',
    'Misc Options': 'misc',
};

const activeTab = ref<SshTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('ssh-active-tab') as SshTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'authentication';
        } catch {
            return 'authentication';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('ssh-active-tab', tab);
    } catch {
        // Storage may be unavailable; tab state still works for this visit.
    }
});

function tabForSection(section: string): SshTab {
    return SECTION_TABS[section] ?? 'authentication';
}

const clientFiles = computed(() => props.configFiles.filter((file) => file.path.includes('ssh_config')));

function openClientFile(path: string) {
    activeTab.value = 'configfiles';
    selectFile(path);
}

const values = reactive<Record<string, string>>({});

for (const def of props.schema) {
    values[def.directive] = props.effective[def.directive.toLowerCase()] ?? '';
}

function settingsFor(section: string): SettingDef[] {
    return props.schema.filter((def) => def.section === section);
}

const confirmSetting = ref<SettingDef | null>(null);
const settingBusy = ref(false);

function submitSetting() {
    if (!confirmSetting.value) {
        return;
    }

    const directive = confirmSetting.value.directive;
    settingBusy.value = true;

    router.post(
        '/ssh/setting',
        { directive, value: values[directive] ?? '' },
        {
            preserveScroll: true,
            onFinish: () => {
                settingBusy.value = false;
                confirmSetting.value = null;
            },
        },
    );
}

function askSetting(def: SettingDef) {
    confirmSetting.value = def;
}

// --- User keys ---

const keyForm = useForm({ username: props.keyUser, key: '' });
const deleteKeyLine = ref<number | null>(null);
const generateOpen = ref(false);
const generated = ref<{ private_key: string; public_key: string } | null>(null);
const generating = ref(false);

function selectKeyUser(username: string) {
    router.get('/ssh', { key_user: username, file: props.selectedFile }, { preserveState: true, preserveScroll: true });
}

function submitAddKey() {
    keyForm.username = props.keyUser;
    keyForm.post('/ssh/keys/add', {
        preserveScroll: true,
        onSuccess: () => keyForm.reset('key'),
    });
}

function submitDeleteKey() {
    if (deleteKeyLine.value === null) {
        return;
    }

    router.post(
        '/ssh/keys/delete',
        { username: props.keyUser, line: deleteKeyLine.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteKeyLine.value = null;
            },
        },
    );
}

async function generateKey() {
    generating.value = true;

    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const response = await fetch('/ssh/keys/generate', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body: new URLSearchParams({ username: props.keyUser }),
        });
        const data = (await response.json()) as {
            ok: boolean;
            private_key: string | null;
            public_key: string | null;
            message: string;
        };

        if (!data.ok || !data.private_key || !data.public_key) {
            window.alert(data.message);
            return;
        }

        generated.value = { private_key: data.private_key, public_key: data.public_key };
    } catch {
        window.alert('Pembuatan pasangan kunci gagal.');
    } finally {
        generating.value = false;
    }
}

function downloadText(filename: string, text: string) {
    const blob = new Blob([text], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    link.click();
    URL.revokeObjectURL(url);
}

// --- Host keys ---

const hostKind = ref('ed25519');
const hostGenerateConfirm = ref(false);
const hostDeleteTarget = ref<HostKey | null>(null);
const hostRotateTarget = ref<HostKey | null>(null);

function submitHostGenerate() {
    router.post(
        '/ssh/host-keys/generate',
        { kind: hostKind.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                hostGenerateConfirm.value = false;
            },
        },
    );
}

function submitHostDelete() {
    if (!hostDeleteTarget.value) {
        return;
    }

    router.post(
        '/ssh/host-keys/delete',
        { name: hostDeleteTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                hostDeleteTarget.value = null;
            },
        },
    );
}

function submitHostRotate() {
    if (!hostRotateTarget.value) {
        return;
    }

    router.post(
        '/ssh/host-keys/rotate',
        { name: hostRotateTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                hostRotateTarget.value = null;
            },
        },
    );
}

// --- Edit config files ---

const fileOptions = computed(() => props.configFiles.map((file) => ({ value: file.path, label: file.label })));
const content = ref(props.content);
const selectedFile = ref(props.selectedFile);
const testing = ref(false);
const confirmSave = ref(false);
const saving = ref(false);

watch(
    () => [props.selectedFile, props.content] as const,
    ([path, value]) => {
        selectedFile.value = path;
        content.value = value;
    },
);

function selectFile(path: string) {
    router.get('/ssh', { file: path, key_user: props.keyUser }, { preserveState: true, preserveScroll: true });
}

function testConfig() {
    testing.value = true;
    router.post(
        '/servers/ssh/test-config',
        { path: selectedFile.value },
        {
            preserveScroll: true,
            onFinish: () => {
                testing.value = false;
            },
        },
    );
}

function saveConfig() {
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
</script>

<template>
    <Head title="SSH Server" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="SSH Server" subtitle="Layanan Server">
        <GlassCard title="SSH Server">
            <template #actions>
                <span
                    v-if="module"
                    class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px]"
                    :class="
                        module.active
                            ? 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                            : 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                    "
                >
                    <span class="h-1.5 w-1.5 rounded-full" :class="module.active ? 'bg-emerald-400' : 'bg-amber-400'" />
                    {{ module.status }}<span v-if="module.version"> · {{ module.package }} {{ module.version }}</span>
                </span>
            </template>
            <p class="text-xs leading-relaxed text-white/40">
                Nilai efektif saat ini dibaca dari `sshd -T`. Mengosongkan isian menghapus direktif tersebut dari
                konfigurasi global (kembali ke default bawaan sshd). Setiap perubahan divalidasi dengan `sshd -t` dan
                layanan dimuat ulang; perubahan Port me-restart SSH.
            </p>
        </GlassCard>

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

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard
                v-for="section in SECTIONS"
                v-show="tabForSection(section) === activeTab"
                :key="section"
                :title="section"
            >
                <div class="space-y-4">
                    <div
                        v-for="def in settingsFor(section)"
                        :key="def.directive"
                        class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4"
                    >
                        <div class="flex flex-wrap items-end justify-between gap-3">
                            <label class="min-w-0 flex-1">
                                <span class="block text-sm font-medium text-white/80">{{ def.label }}</span>
                                <span class="mt-0.5 block font-mono text-[11px] text-white/35">
                                    {{ def.directive
                                    }}<span v-if="effective[def.directive.toLowerCase()]">
                                        · efektif: {{ effective[def.directive.toLowerCase()] }}</span
                                    >
                                </span>
                                <select
                                    v-if="def.kind === 'select'"
                                    v-model="values[def.directive]"
                                    class="glass-input mt-2 font-mono text-xs"
                                >
                                    <option value="">(default / hapus baris)</option>
                                    <option v-for="option in def.options" :key="option" :value="option">
                                        {{ option }}
                                    </option>
                                </select>
                                <input
                                    v-else
                                    v-model="values[def.directive]"
                                    type="text"
                                    :placeholder="
                                        def.kind === 'number'
                                            ? '(kosongkan untuk default)'
                                            : '(kosongkan untuk menghapus)'
                                    "
                                    class="glass-input mt-2 font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="askSetting(def)"
                            >
                                Terapkan
                            </button>
                        </div>
                    </div>
                </div>
            </GlassCard>
        </div>

        <GlassCard v-if="activeTab === 'client'" title="Client Host Options">
            <p class="text-xs leading-relaxed text-white/40">
                Opsi klien berikut adalah file konfigurasi klien global. Pilih file untuk membuka editornya di tab Edit
                Config Files, ubah isinya, lalu uji dengan tombol Tes konfigurasi sebelum menyimpan.
            </p>
            <div class="mt-4 flex flex-wrap gap-2">
                <button
                    v-for="file in clientFiles"
                    :key="file.path"
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-3.5 py-2 text-left transition hover:border-white/20 hover:bg-white/10"
                    @click="openClientFile(file.path)"
                >
                    <span class="block text-xs font-medium text-white/80">{{ file.label }}</span>
                    <span class="block font-mono text-[11px] text-white/35">{{ file.path }}</span>
                </button>
                <p v-if="clientFiles.length === 0" class="text-xs text-white/30">
                    Tidak ada file konfigurasi klien yang ditemukan.
                </p>
            </div>
        </GlassCard>

        <GlassCard v-if="activeTab === 'userkeys'" title="User SSH Key Setup">
            <template #actions>
                <span class="text-xs text-white/30">authorized_keys per pengguna</span>
            </template>
            <div class="mb-4 flex flex-wrap items-end gap-3">
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Pengguna</span>
                    <SearchableSelect
                        :model-value="keyUser"
                        :options="users.map((name) => ({ value: name, label: name }))"
                        class="w-64"
                        @update:model-value="selectKeyUser"
                    />
                </label>
                <button
                    type="button"
                    :disabled="generating"
                    class="rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-60"
                    @click="generateKey"
                >
                    {{ generating ? 'Membuat…' : 'Generate keypair (ed25519)' }}
                </button>
            </div>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Baris</th>
                            <th class="px-2 py-2 font-medium">Fingerprint</th>
                            <th class="px-2 py-2 font-medium">Tipe</th>
                            <th class="px-2 py-2 font-medium">Komentar</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="key in keys" :key="key.line" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/40">{{ key.line }}</td>
                            <td class="px-2 py-2.5 text-white/70">{{ key.fingerprint || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ key.kind || '—' }}</td>
                            <td class="max-w-56 truncate px-2 py-2.5 text-white/50" :title="key.comment">
                                {{ key.comment || '—' }}
                            </td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="deleteKeyLine = key.line"
                                >
                                    Hapus
                                </button>
                            </td>
                        </tr>
                        <tr v-if="keys.length === 0">
                            <td colspan="5" class="px-2 py-6 text-center text-white/30">
                                Belum ada kunci untuk {{ keyUser }}.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <form class="mt-4 space-y-3 border-t border-white/10 pt-4" @submit.prevent="submitAddKey">
                <label class="block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Tambah kunci publik</label
                >
                <textarea
                    v-model="keyForm.key"
                    rows="3"
                    spellcheck="false"
                    placeholder="ssh-ed25519 AAAA... komentar"
                    class="glass-editor resize-y"
                />
                <p v-if="keyForm.errors.key" class="text-xs text-rose-300">{{ keyForm.errors.key }}</p>
                <button
                    type="submit"
                    :disabled="keyForm.processing"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Tambahkan kunci
                </button>
            </form>
        </GlassCard>

        <GlassCard v-if="activeTab === 'hostkeys'" title="Host SSH Keys">
            <template #actions>
                <span class="text-xs text-white/30">{{ hostKeys.length }} kunci</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[720px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">File</th>
                            <th class="px-2 py-2 font-medium">Tipe</th>
                            <th class="px-2 py-2 font-medium">Bits</th>
                            <th class="px-2 py-2 font-medium">Fingerprint</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="hostKey in hostKeys" :key="hostKey.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ hostKey.name }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ hostKey.kind }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ hostKey.bits }}</td>
                            <td class="max-w-72 truncate px-2 py-2.5 text-white/50" :title="hostKey.fingerprint">
                                {{ hostKey.fingerprint }}
                            </td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        type="button"
                                        class="rounded-md border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] font-medium text-amber-200 transition hover:bg-amber-400/20"
                                        @click="hostRotateTarget = hostKey"
                                    >
                                        Rotate
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="hostDeleteTarget = hostKey"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="hostKeys.length === 0">
                            <td colspan="5" class="px-2 py-6 text-center text-white/30">Belum ada kunci host.</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <form
                class="mt-4 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                @submit.prevent="hostGenerateConfirm = true"
            >
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        >Jenis kunci baru</span
                    >
                    <select v-model="hostKind" class="glass-input w-44 font-mono text-xs">
                        <option value="ed25519">ed25519</option>
                        <option value="ecdsa">ecdsa</option>
                        <option value="rsa">rsa</option>
                        <option value="dsa">dsa</option>
                    </select>
                </label>
                <button
                    type="submit"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                >
                    Generate kunci host
                </button>
            </form>
        </GlassCard>

        <GlassCard v-if="activeTab === 'configfiles'" title="Edit Config Files">
            <template #actions>
                <span class="font-mono text-[11px] text-white/30">{{ fileExists ? 'ada' : 'belum ada' }}</span>
            </template>
            <SearchableSelect
                :model-value="selectedFile"
                :options="fileOptions"
                placeholder="Cari file konfigurasi…"
                class="mb-3 w-full sm:w-96"
                @update:model-value="selectFile"
            />
            <textarea v-model="content" rows="20" spellcheck="false" class="glass-editor resize-y" />
            <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
                <p class="text-xs text-white/30">
                    File server divalidasi `sshd -t`, file klien dengan `ssh -G` sebelum disimpan.
                </p>
                <div class="flex shrink-0 gap-2">
                    <button
                        type="button"
                        :disabled="testing || !fileExists"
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
        </GlassCard>

        <div
            v-if="confirmSetting"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetting = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan pengaturan?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    <span class="font-mono text-white/80">{{ confirmSetting.directive }}</span> =
                    <span class="font-mono text-white/80">{{
                        values[confirmSetting.directive] || '(dihapus dari konfigurasi)'
                    }}</span>
                </p>
                <p v-if="confirmSetting.directive === 'Port'" class="mt-2 text-sm leading-relaxed text-amber-200/80">
                    Perubahan Port me-restart SSH — pastikan port baru dapat dijangkau dari sisi kamu agar tidak
                    terkunci keluar.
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
                        @click="submitSetting"
                    >
                        {{ settingBusy ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="generated"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="generated = null"
        >
            <section class="glass-card w-full max-w-lg p-6">
                <h2 class="text-lg font-semibold">Pasangan kunci dibuat</h2>
                <p class="mt-2 text-sm leading-relaxed text-amber-200/80">
                    Simpan kunci privat sekarang dengan aman — kunci ini tidak akan ditampilkan lagi.
                </p>
                <label class="mt-4 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Kunci privat (id_ed25519)</label
                >
                <textarea
                    :value="generated.private_key"
                    rows="6"
                    readonly
                    spellcheck="false"
                    class="glass-editor mt-2 resize-y"
                />
                <label class="mt-4 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Kunci publik</label
                >
                <textarea
                    :value="generated.public_key"
                    rows="2"
                    readonly
                    spellcheck="false"
                    class="glass-editor mt-2 resize-y"
                />
                <div class="mt-5 flex flex-wrap justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="generated = null"
                    >
                        Tutup
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="downloadText('id_ed25519', generated?.private_key ?? '')"
                    >
                        Unduh kunci privat
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteKeyLine !== null"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteKeyLine = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus kunci?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Kunci baris {{ deleteKeyLine }} milik {{ keyUser }} akan dihapus dari authorized_keys. Perangkat
                    yang memakai kunci ini tidak akan bisa login lagi.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteKeyLine = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDeleteKey"
                    >
                        Hapus kunci
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="hostDeleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="hostDeleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus kunci host?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">
                    {{ hostDeleteTarget.name }}
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Kunci terakhir tidak dapat dihapus. Restart SSH setelah ini agar perubahan berlaku.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="hostDeleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitHostDelete"
                    >
                        Hapus kunci
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="hostRotateTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="hostRotateTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Rotate kunci host?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">
                    {{ hostRotateTarget.name }}
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Kunci lama disimpan sebagai cadangan bertanda waktu. Semua klien akan melihat peringatan kunci host
                    berubah dan harus memperbarui known_hosts mereka.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="hostRotateTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-amber-500/25 transition hover:brightness-110"
                        @click="submitHostRotate"
                    >
                        Rotate kunci
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="hostGenerateConfirm"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="hostGenerateConfirm = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Generate kunci host {{ hostKind }}?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Kunci baru dibuat di
                    <span class="font-mono text-white/80">/etc/ssh/ssh_host_{{ hostKind }}_key</span>. Restart SSH agar
                    terpakai.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="hostGenerateConfirm = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitHostGenerate"
                    >
                        Generate kunci
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmSave"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSave = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan konfigurasi?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">{{ selectedFile }}</p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    File divalidasi sebelum disimpan; bila gagal, perubahan dibatalkan otomatis.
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
                        @click="saveConfig"
                    >
                        {{ saving ? 'Menyimpan…' : 'Simpan' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
