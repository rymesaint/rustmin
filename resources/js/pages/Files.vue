<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Entry {
    name: string;
    path: string;
    kind: string;
    is_dir: boolean;
    size: number;
    mode: string;
    owner: string;
    modified: number;
}

interface Props {
    user: string;
    hostname: string;
    path: string;
    parent: string | null;
    entries: Entry[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const currentPath = ref(props.path);
const parentPath = ref<string | null>(props.parent);
const entries = ref<Entry[]>(props.entries);
const pathInput = ref(props.path);
const search = ref('');
const showHidden = ref(false);
const loading = ref(false);
const loadError = ref('');

const QUICK_DIRS = ['/', '/home', '/root', '/etc', '/var/www', '/opt', '/tmp'];

const hiddenCount = computed(() => entries.value.filter((entry) => entry.name.startsWith('.')).length);

const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();
    return entries.value.filter((entry) => {
        if (!showHidden.value && entry.name.startsWith('.')) {
            return false;
        }
        return !query || entry.name.toLowerCase().includes(query);
    });
});

function joinPath(dir: string, name: string): string {
    const trimmed = name.trim();
    if (trimmed.startsWith('/')) {
        return trimmed;
    }
    return dir === '/' ? `/${trimmed}` : `${dir.replace(/\/+$/, '')}/${trimmed}`;
}

watch(
    () => [props.path, props.parent, props.entries] as const,
    ([path, parent, entriesValue]) => {
        currentPath.value = path;
        parentPath.value = parent;
        pathInput.value = path;
        entries.value = entriesValue;
    },
);

function navigate(path: string) {
    router.get('/files', { path }, { preserveState: true, preserveScroll: true, replace: true });
}

async function load(path: string) {
    loading.value = true;
    loadError.value = '';
    try {
        const response = await fetch(`/files/list?path=${encodeURIComponent(path)}`, {
            headers: { Accept: 'application/json' },
        });
        if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
        }
        const data = (await response.json()) as { path: string; parent: string | null; entries: Entry[] };
        currentPath.value = data.path;
        parentPath.value = data.parent;
        pathInput.value = data.path;
        entries.value = data.entries;
    } catch {
        loadError.value = 'Direktori tidak dapat dibaca.';
    } finally {
        loading.value = false;
    }
}

function goToInput() {
    const target = pathInput.value.trim();
    if (target.startsWith('/')) {
        navigate(target);
    }
}

function openEntry(entry: Entry) {
    if (entry.is_dir) {
        navigate(entry.path);
    } else {
        void openEditor(entry.path);
    }
}

function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatDate(unixSeconds: number): string {
    return unixSeconds > 0 ? new Date(unixSeconds * 1000).toLocaleString('id-ID') : '—';
}

function kindLabel(entry: Entry): string {
    if (entry.is_dir) return 'Direktori';
    if (entry.kind === 'l') return 'Tautan';
    return 'File';
}

function symbolicToOctal(mode: string): string {
    if (mode.length < 10) return '644';
    const bit = (chars: string) =>
        (chars[0] === 'r' ? 4 : 0) +
        (chars[1] === 'w' ? 2 : 0) +
        (chars[2] === 'x' || chars[2] === 's' || chars[2] === 't' ? 1 : 0);
    const tri = (start: number) => bit(mode.slice(start, start + 3));
    return `${tri(1)}${tri(4)}${tri(7)}`;
}

// --- Editor teks ---

const editorOpen = ref(false);
const editingPath = ref('');
const editingName = ref('');
const editingContent = ref('');
const editingBinary = ref(false);
const editorMessage = ref('');
const editorLoading = ref(false);
const confirmSave = ref(false);
const editorArea = ref<HTMLTextAreaElement | null>(null);

async function openEditor(path: string) {
    editingPath.value = path;
    editingName.value = path.split('/').filter(Boolean).pop() ?? path;
    editingContent.value = '';
    editingBinary.value = false;
    editorMessage.value = '';
    editorOpen.value = true;
    editorLoading.value = true;
    try {
        const response = await fetch(`/files/read?path=${encodeURIComponent(path)}`, {
            headers: { Accept: 'application/json' },
        });
        const data = (await response.json()) as {
            path: string;
            name: string;
            content: string;
            binary: boolean;
            exists: boolean;
            message: string;
        };
        editingPath.value = data.path;
        editingName.value = data.name;
        editingContent.value = data.content;
        editingBinary.value = data.binary;
        editorMessage.value = data.message || (data.binary ? 'File biner — tidak dapat diedit sebagai teks.' : '');
        await nextTick();
        editorArea.value?.focus();
    } catch {
        editorMessage.value = 'File tidak dapat dibuka.';
    } finally {
        editorLoading.value = false;
    }
}

function submitSave() {
    router.post(
        '/files/write',
        { path: editingPath.value, content: editingContent.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmSave.value = false;
                editorOpen.value = false;
                void load(currentPath.value);
            },
        },
    );
}

// --- Modal aksi ---

const deleteTarget = ref<Entry | null>(null);
const renameTarget = ref<Entry | null>(null);
const renameValue = ref('');
const copyTarget = ref<Entry | null>(null);
const copyValue = ref('');
const chmodTarget = ref<Entry | null>(null);
const chmodValue = ref('644');
const chownTarget = ref<Entry | null>(null);
const chownOwner = ref('');
const chownGroup = ref('');
const mkdirOpen = ref(false);
const mkdirName = ref('');
const createOpen = ref(false);
const createName = ref('');

function openRename(entry: Entry) {
    renameTarget.value = entry;
    renameValue.value = entry.path;
}

function openCopy(entry: Entry) {
    copyTarget.value = entry;
    copyValue.value = `${entry.path}.copy`;
}

function openChmod(entry: Entry) {
    chmodTarget.value = entry;
    chmodValue.value = symbolicToOctal(entry.mode);
}

function openChown(entry: Entry) {
    chownTarget.value = entry;
    const [owner, group] = entry.owner.split(':');
    chownOwner.value = owner ?? '';
    chownGroup.value = group ?? '';
}

function submitDelete() {
    if (!deleteTarget.value) return;
    const path = deleteTarget.value.path;
    router.post(
        '/files/delete',
        { path },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
                if (editingPath.value === path) {
                    editingPath.value = '';
                    editingContent.value = '';
                }
                void load(currentPath.value);
            },
        },
    );
}

function submitRename() {
    if (!renameTarget.value) return;
    router.post(
        '/files/rename',
        { src: renameTarget.value.path, dst: renameValue.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                renameTarget.value = null;
                void load(currentPath.value);
            },
        },
    );
}

function submitCopy() {
    if (!copyTarget.value) return;
    router.post(
        '/files/copy',
        { src: copyTarget.value.path, dst: copyValue.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                copyTarget.value = null;
                void load(currentPath.value);
            },
        },
    );
}

function submitChmod() {
    if (!chmodTarget.value) return;
    router.post(
        '/files/chmod',
        { path: chmodTarget.value.path, mode: chmodValue.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                chmodTarget.value = null;
                void load(currentPath.value);
            },
        },
    );
}

function submitChown() {
    if (!chownTarget.value) return;
    router.post(
        '/files/chown',
        { path: chownTarget.value.path, owner: chownOwner.value.trim(), group: chownGroup.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                chownTarget.value = null;
                void load(currentPath.value);
            },
        },
    );
}

function submitMkdir() {
    router.post(
        '/files/mkdir',
        { path: joinPath(currentPath.value, mkdirName.value) },
        {
            preserveScroll: true,
            onSuccess: () => {
                mkdirOpen.value = false;
                mkdirName.value = '';
                void load(currentPath.value);
            },
        },
    );
}

function submitCreate() {
    router.post(
        '/files/create',
        { path: joinPath(currentPath.value, createName.value) },
        {
            preserveScroll: true,
            onSuccess: () => {
                createOpen.value = false;
                createName.value = '';
                void load(currentPath.value);
            },
        },
    );
}

// --- Upload & unduh dari web ---

const uploadOpen = ref(false);
const uploadBusy = ref(false);
const uploadForm = useForm({ dir: props.path, file: null as File | null });

watch(currentPath, (dir) => {
    uploadForm.dir = dir;
});

function onFileChange(event: Event) {
    const input = event.target as HTMLInputElement;
    uploadForm.file = input.files && input.files.length > 0 ? input.files[0] : null;
}

function submitUpload() {
    uploadBusy.value = true;
    uploadForm.post('/files/upload', {
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => {
            uploadOpen.value = false;
            uploadForm.reset('file');
            void load(currentPath.value);
        },
        onFinish: () => {
            uploadBusy.value = false;
        },
    });
}

const webOpen = ref(false);
const webUrl = ref('');
const webBusy = ref(false);

function submitWeb() {
    webBusy.value = true;
    router.post(
        '/files/download-web',
        { url: webUrl.value.trim(), dir: currentPath.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                webOpen.value = false;
                webUrl.value = '';
                void load(currentPath.value);
            },
            onFinish: () => {
                webBusy.value = false;
            },
        },
    );
}

function downloadHref(entry: Entry): string {
    return `/files/download?path=${encodeURIComponent(entry.path)}`;
}
</script>

<template>
    <Head title="File Manager" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="File Manager" subtitle="Sistem">
        <GlassCard title="File Manager">
            <template #actions>
                <span class="text-xs text-white/30">{{ loading ? 'Memuat…' : `${filtered.length} item` }}</span>
            </template>

            <div class="mb-3 flex flex-wrap items-end gap-2">
                <button
                    v-if="parentPath"
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-3 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="navigate(parentPath)"
                >
                    ↑ Naik
                </button>
                <input
                    v-model="pathInput"
                    type="text"
                    spellcheck="false"
                    class="glass-input min-w-52 flex-1 font-mono text-xs"
                    @keyup.enter="goToInput"
                />
                <button
                    type="button"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    @click="goToInput"
                >
                    Buka
                </button>
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-3 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="load(currentPath)"
                >
                    Refresh
                </button>
            </div>

            <div class="mb-4 flex flex-wrap items-center gap-1.5">
                <button
                    v-for="dir in QUICK_DIRS"
                    :key="dir"
                    type="button"
                    class="rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-white/60 transition hover:border-white/20 hover:text-white"
                    @click="navigate(dir)"
                >
                    {{ dir }}
                </button>
                <button
                    type="button"
                    class="ml-auto rounded-lg border px-2.5 py-1.5 text-[11px] transition"
                    :class="
                        showHidden
                            ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                            : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                    "
                    @click="showHidden = !showHidden"
                >
                    {{ showHidden ? 'Sembunyikan' : 'Tampilkan' }} file tersembunyi<span v-if="hiddenCount > 0">
                        ({{ hiddenCount }})</span
                    >
                </button>
                <input
                    v-model="search"
                    type="search"
                    placeholder="Saring nama…"
                    class="glass-input w-44 py-1.5 text-xs"
                />
            </div>

            <p v-if="loadError" class="mb-3 text-xs text-rose-300">{{ loadError }}</p>
            <p class="mb-3 font-mono text-[11px] text-white/35">{{ currentPath }}</p>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Nama</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="hidden px-2 py-2 font-medium md:table-cell">Hak akses</th>
                            <th class="hidden px-2 py-2 font-medium lg:table-cell">Pemilik</th>
                            <th class="hidden px-2 py-2 font-medium xl:table-cell">Diubah</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="entry in filtered"
                            :key="entry.path"
                            class="cursor-pointer transition hover:bg-white/[0.03]"
                            @click="openEntry(entry)"
                        >
                            <td class="max-w-72 px-2 py-2.5">
                                <span :class="entry.is_dir ? 'text-cyan-300' : 'text-white/75'"
                                    >{{ entry.is_dir ? '▸' : '·' }} {{ entry.name }}</span
                                >
                                <span class="ml-2 text-[10px] uppercase text-white/25">{{ kindLabel(entry) }}</span>
                            </td>
                            <td class="px-2 py-2.5 text-white/50">{{ entry.is_dir ? '—' : formatSize(entry.size) }}</td>
                            <td class="hidden px-2 py-2.5 text-white/50 md:table-cell">{{ entry.mode }}</td>
                            <td class="hidden px-2 py-2.5 text-white/50 lg:table-cell">{{ entry.owner }}</td>
                            <td class="hidden px-2 py-2.5 text-white/40 xl:table-cell">
                                {{ formatDate(entry.modified) }}
                            </td>
                            <td class="px-2 py-2.5" @click.stop>
                                <div class="flex flex-wrap justify-end gap-1">
                                    <button
                                        v-if="!entry.is_dir"
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openEntry(entry)"
                                    >
                                        Edit
                                    </button>
                                    <a
                                        :href="downloadHref(entry)"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2 py-1 text-[11px] text-indigo-200 transition hover:bg-indigo-400/20"
                                        >Unduh</a
                                    >
                                    <button
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openRename(entry)"
                                    >
                                        Rename
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openCopy(entry)"
                                    >
                                        Salin
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openChmod(entry)"
                                    >
                                        Mode
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openChown(entry)"
                                    >
                                        Pemilik
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[11px] text-rose-300 transition hover:bg-rose-400/20"
                                        @click="deleteTarget = entry"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="filtered.length === 0 && !loading">
                            <td colspan="6" class="px-2 py-6 text-center text-white/30">
                                Direktori kosong atau tidak ada yang cocok.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <GlassCard title="Transfer File">
            <div class="flex flex-wrap gap-2">
                <button
                    type="button"
                    class="rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                    @click="uploadOpen = true"
                >
                    Upload ke server…
                </button>
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="webOpen = true"
                >
                    Unduh dari web…
                </button>
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="mkdirOpen = true"
                >
                    Folder baru…
                </button>
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="createOpen = true"
                >
                    File baru…
                </button>
            </div>
            <p class="mt-4 text-xs leading-relaxed text-white/40">
                Upload masuk ke direktori yang sedang dibuka ({{ currentPath }}), maks 100 MB per file. Unduh dari web
                hanya menerima URL http/https (maks 500 MB). Unduh dari server tersedia di tombol Unduh setiap baris —
                direktori diunduh sebagai .tar.gz.
            </p>
            <p v-if="errors.dir || errors.file" class="mt-3 text-xs text-rose-300">{{ errors.dir || errors.file }}</p>
        </GlassCard>

        <div
            v-if="deleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus {{ deleteTarget.is_dir ? 'direktori' : 'file' }}?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">{{ deleteTarget.path }}</p>
                <p v-if="deleteTarget.is_dir" class="mt-2 text-sm text-white/50">
                    Seluruh isi direktori ikut terhapus permanen.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDelete"
                    >
                        Hapus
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
                <h2 class="text-lg font-semibold">Simpan perubahan?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/60">{{ editingPath }}</p>
                <p class="mt-2 text-sm text-white/50">
                    Isi file saat ini ditimpa tanpa cadangan. Pastikan perubahan sudah benar.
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
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitSave"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="renameTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="renameTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Rename / pindah</h2>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50">Path tujuan</label>
                <input
                    v-model="renameValue"
                    type="text"
                    spellcheck="false"
                    class="glass-input mt-1.5 font-mono text-xs"
                />
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="renameTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitRename"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="copyTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="copyTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Salin ke</h2>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Path tujuan (harus belum ada)</label
                >
                <input
                    v-model="copyValue"
                    type="text"
                    spellcheck="false"
                    class="glass-input mt-1.5 font-mono text-xs"
                />
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="copyTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitCopy"
                    >
                        Salin
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="chmodTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="chmodTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Mode</h2>
                <p class="mt-1 break-all font-mono text-xs text-white/50">{{ chmodTarget.path }}</p>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Mode oktal (3–4 digit)</label
                >
                <input
                    v-model="chmodValue"
                    type="text"
                    maxlength="4"
                    spellcheck="false"
                    class="glass-input mt-1.5 w-32 font-mono text-xs"
                />
                <p class="mt-2 text-xs text-white/35">Contoh: 755 untuk direktori, 644 untuk file.</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="chmodTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitChmod"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="chownTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="chownTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Pemilik</h2>
                <p class="mt-1 break-all font-mono text-xs text-white/50">{{ chownTarget.path }}</p>
                <div class="mt-3 grid grid-cols-2 gap-3">
                    <label class="block text-xs font-medium uppercase tracking-wider text-white/50">
                        Pengguna
                        <input
                            v-model="chownOwner"
                            type="text"
                            spellcheck="false"
                            class="glass-input mt-1.5 font-mono text-xs"
                        />
                    </label>
                    <label class="block text-xs font-medium uppercase tracking-wider text-white/50">
                        Grup
                        <input
                            v-model="chownGroup"
                            type="text"
                            spellcheck="false"
                            class="glass-input mt-1.5 font-mono text-xs"
                        />
                    </label>
                </div>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="chownTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitChown"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="mkdirOpen"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="mkdirOpen = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Folder baru</h2>
                <p class="mt-1 font-mono text-xs text-white/45">di {{ currentPath }}</p>
                <input
                    v-model="mkdirName"
                    type="text"
                    placeholder="nama-folder"
                    spellcheck="false"
                    class="glass-input mt-3 font-mono text-xs"
                    @keyup.enter="submitMkdir"
                />
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="mkdirOpen = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitMkdir"
                    >
                        Buat folder
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="createOpen"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="createOpen = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">File baru</h2>
                <p class="mt-1 font-mono text-xs text-white/45">di {{ currentPath }}</p>
                <input
                    v-model="createName"
                    type="text"
                    placeholder="nama-file.txt"
                    spellcheck="false"
                    class="glass-input mt-3 font-mono text-xs"
                    @keyup.enter="submitCreate"
                />
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="createOpen = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitCreate"
                    >
                        Buat file
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="uploadOpen"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="uploadOpen = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Upload ke server</h2>
                <p class="mt-1 font-mono text-xs text-white/45">tujuan: {{ currentPath }}</p>
                <input
                    type="file"
                    class="mt-4 block w-full text-xs text-white/60 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-2 file:text-xs file:text-white/80"
                    @change="onFileChange"
                />
                <p class="mt-2 text-xs text-white/35">Maks 100 MB. File dengan nama yang sama akan ditimpa.</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="uploadOpen = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="uploadBusy || !uploadForm.file"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitUpload"
                    >
                        {{ uploadBusy ? 'Mengunggah…' : 'Upload' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="webOpen"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="webOpen = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Unduh dari web</h2>
                <p class="mt-1 font-mono text-xs text-white/45">tujuan: {{ currentPath }}</p>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50">URL</label>
                <input
                    v-model="webUrl"
                    type="url"
                    placeholder="https://contoh.com/file.zip"
                    spellcheck="false"
                    class="glass-input mt-1.5 font-mono text-xs"
                    @keyup.enter="submitWeb"
                />
                <p v-if="errors.url" class="mt-2 text-xs text-rose-300">{{ errors.url }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="webOpen = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="webBusy || !webUrl.trim()"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitWeb"
                    >
                        {{ webBusy ? 'Mengunduh…' : 'Unduh' }}
                    </button>
                </div>
            </section>
        </div>
        <div
            v-if="editorOpen"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 px-4 py-6 backdrop-blur-sm"
            @click.self="editorOpen = false"
        >
            <section class="glass-card flex max-h-full w-full max-w-3xl flex-col p-6">
                <div class="flex items-start justify-between gap-3">
                    <div class="min-w-0">
                        <h2 class="text-lg font-semibold">Edit File</h2>
                        <p class="mt-0.5 truncate font-mono text-xs text-white/45" :title="editingPath">
                            {{ editingPath }}
                        </p>
                    </div>
                    <button
                        type="button"
                        class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="editorOpen = false"
                    >
                        Tutup
                    </button>
                </div>
                <p v-if="editorMessage" class="mt-3 text-xs text-amber-200/80">{{ editorMessage }}</p>
                <p v-if="editorLoading" class="mt-4 text-xs text-white/40">Membaca file…</p>
                <textarea
                    v-else-if="!editingBinary"
                    ref="editorArea"
                    v-model="editingContent"
                    rows="22"
                    spellcheck="false"
                    class="glass-editor mt-4 min-h-0 flex-1 resize-y overflow-y-auto"
                />
                <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
                    <p class="text-xs text-white/30">Maks 2 MB. File ditimpa langsung tanpa cadangan.</p>
                    <button
                        v-if="!editingBinary && !editorLoading"
                        type="button"
                        class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmSave = true"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
