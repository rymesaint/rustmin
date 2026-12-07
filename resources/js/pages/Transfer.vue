<script setup lang="ts">
import { Head, Link, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Props {
    user: string;
    hostname: string;
    defaultDir: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

// Pemilih direktori (browse)

interface BrowseEntry {
    name: string;
    path: string;
    is_dir: boolean;
}

type BrowseMode = 'upload' | 'web' | 'server';

const browseMode = ref<BrowseMode | null>(null);
const browsePath = ref(props.defaultDir);
const browseParent = ref<string | null>(null);
const browseEntries = ref<BrowseEntry[]>([]);
const browseLoading = ref(false);
const browseError = ref('');
const browseShowHidden = ref(false);

const visibleBrowseEntries = computed(() =>
    browseShowHidden.value ? browseEntries.value : browseEntries.value.filter((entry) => !entry.name.startsWith('.')),
);

function parentOf(path: string): string {
    const idx = path.replace(/\/+$/, '').lastIndexOf('/');
    return idx <= 0 ? '/' : path.slice(0, idx);
}

async function loadBrowse(path: string) {
    browseLoading.value = true;
    browseError.value = '';
    try {
        const response = await fetch(`/files/list?path=${encodeURIComponent(path)}`, {
            headers: { Accept: 'application/json' },
        });
        if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
        }
        const data = (await response.json()) as { path: string; parent: string | null; entries: BrowseEntry[] };
        browsePath.value = data.path;
        browseParent.value = data.parent;
        browseEntries.value = data.entries;
    } catch {
        browseError.value = 'Direktori tidak dapat dibaca.';
        browseEntries.value = [];
    } finally {
        browseLoading.value = false;
    }
}

function openBrowse(mode: BrowseMode) {
    browseMode.value = mode;
    const current = mode === 'upload' ? uploadForm.dir : mode === 'web' ? webForm.dir : serverPath.value;
    const start =
        current && current.startsWith('/') ? (mode === 'server' ? parentOf(current) : current) : props.defaultDir;
    browseShowHidden.value = false;
    void loadBrowse(start);
}

function pickBrowseEntry(entry: BrowseEntry) {
    if (entry.is_dir) {
        void loadBrowse(entry.path);
    } else if (browseMode.value === 'server') {
        serverPath.value = entry.path;
        browseMode.value = null;
    }
}

function confirmBrowseDir() {
    if (browseMode.value === 'upload') {
        uploadForm.dir = browsePath.value;
    } else if (browseMode.value === 'web') {
        webForm.dir = browsePath.value;
    } else if (browseMode.value === 'server') {
        serverPath.value = browsePath.value;
    }
    browseMode.value = null;
}

// Upload ke server

const uploadForm = useForm({
    dir: props.defaultDir,
    file: null as File | null,
});
const uploadBusy = ref(false);

function onFileChange(event: Event) {
    const input = event.target as HTMLInputElement;
    uploadForm.file = input.files && input.files.length > 0 ? input.files[0] : null;
}

function submitUpload() {
    uploadBusy.value = true;
    uploadForm.post('/files/upload', {
        forceFormData: true,
        preserveScroll: true,
        onFinish: () => {
            uploadBusy.value = false;
        },
    });
}

// Unduh dari web

const webForm = useForm({
    url: '',
    dir: props.defaultDir,
});

// Unduh dari server

const serverPath = ref('');

const serverDownloadHref = computed(() =>
    serverPath.value.trim().startsWith('/')
        ? `/files/download?path=${encodeURIComponent(serverPath.value.trim())}`
        : '#',
);
</script>

<template>
    <Head title="Upload & Download" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Upload & Download" subtitle="Sistem">
        <div class="grid items-start gap-4 xl:grid-cols-3">
            <GlassCard title="Upload ke Server">
                <p class="mb-4 text-xs leading-relaxed text-white/40">
                    Unggah file dari komputer kamu ke direktori tujuan di server. Maks 100 MB per file; nama yang sama
                    ditimpa.
                </p>
                <form class="space-y-3" @submit.prevent="submitUpload">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Direktori tujuan</span
                        >
                        <div class="flex gap-2">
                            <input
                                v-model="uploadForm.dir"
                                type="text"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                            <button
                                type="button"
                                class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="openBrowse('upload')"
                            >
                                Browse…
                            </button>
                        </div>
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">File</span>
                        <input
                            type="file"
                            class="block w-full text-xs text-white/60 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-2 file:text-xs file:text-white/80"
                            @change="onFileChange"
                        />
                    </label>
                    <p v-if="errors.dir || errors.file" class="text-xs text-rose-300">
                        {{ errors.dir || errors.file }}
                    </p>
                    <button
                        type="submit"
                        :disabled="uploadBusy || !uploadForm.file"
                        class="w-full rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        {{ uploadBusy ? 'Mengunggah…' : 'Upload ke server' }}
                    </button>
                </form>
            </GlassCard>

            <GlassCard title="Download dari Web">
                <p class="mb-4 text-xs leading-relaxed text-white/40">
                    Server mengunduh file dari URL http/https ke direktori tujuan (maks 500 MB). Nama file diambil dari
                    URL; bila sudah ada, ditambahkan akhiran nomor.
                </p>
                <form class="space-y-3" @submit.prevent="webForm.post('/files/download-web', { preserveScroll: true })">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">URL</span>
                        <input
                            v-model="webForm.url"
                            type="url"
                            placeholder="https://contoh.com/file.zip"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Direktori tujuan</span
                        >
                        <div class="flex gap-2">
                            <input
                                v-model="webForm.dir"
                                type="text"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                            <button
                                type="button"
                                class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="openBrowse('web')"
                            >
                                Browse…
                            </button>
                        </div>
                    </label>
                    <p v-if="errors.url" class="text-xs text-rose-300">{{ errors.url }}</p>
                    <button
                        type="submit"
                        :disabled="webForm.processing || !webForm.url.trim()"
                        class="w-full rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        {{ webForm.processing ? 'Mengunduh…' : 'Download dari web' }}
                    </button>
                </form>
            </GlassCard>

            <GlassCard title="Download dari Server">
                <p class="mb-4 text-xs leading-relaxed text-white/40">
                    Unduh file dari server ke komputer kamu. Direktori diunduh sebagai .tar.gz. File hasil salinan
                    sementara dibersihkan otomatis setelah 15 menit.
                </p>
                <div class="space-y-3">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Path file / folder di server</span
                        >
                        <div class="flex gap-2">
                            <input
                                v-model="serverPath"
                                type="text"
                                placeholder="/home/app/public_html/file.zip"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                            <button
                                type="button"
                                class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="openBrowse('server')"
                            >
                                Browse…
                            </button>
                        </div>
                    </label>
                    <a
                        :href="serverDownloadHref"
                        class="block w-full rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-center text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                        :class="serverDownloadHref === '#' ? 'pointer-events-none opacity-40' : ''"
                    >
                        Download dari server
                    </a>
                    <p class="text-[11px] leading-relaxed text-white/30">
                        Tips: untuk melihat isi folder dan mengunduh per file, gunakan juga
                        <Link href="/files" class="text-indigo-300 underline-offset-2 hover:underline"
                            >File Manager</Link
                        >
                        — setiap baris punya tombol Unduh.
                    </p>
                </div>
            </GlassCard>
        </div>

        <GlassCard title="Catatan">
            <ul class="list-disc space-y-1.5 pl-5 text-xs leading-relaxed text-white/40">
                <li>Semua transfer membutuhkan direktori/path absolut yang valid dan tercatat di audit log panel.</li>
                <li>Path sensitif seperti /etc/shadow serta /proc, /sys, /dev, /run tidak dapat diakses.</li>
                <li>Batas unduh dari web 500 MB; koneksi yang terputus di tengah membatalkan file hasil.</li>
            </ul>
        </GlassCard>
        <div
            v-if="browseMode"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="browseMode = null"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <h2 class="text-lg font-semibold">
                    {{ browseMode === 'server' ? 'Pilih file atau folder' : 'Pilih direktori tujuan' }}
                </h2>
                <div class="mt-3 flex flex-wrap items-center gap-2">
                    <button
                        v-if="browseParent"
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="loadBrowse(browseParent)"
                    >
                        ↑ Naik
                    </button>
                    <p class="min-w-0 flex-1 truncate font-mono text-[11px] text-white/45" :title="browsePath">
                        {{ browsePath }}
                    </p>
                    <label class="flex cursor-pointer items-center gap-1.5 text-[11px] text-white/50">
                        <input v-model="browseShowHidden" type="checkbox" class="glass-check" />
                        Tersembunyi
                    </label>
                </div>
                <p v-if="browseError" class="mt-2 text-xs text-rose-300">{{ browseError }}</p>
                <div
                    class="glass-scroll mt-3 min-h-40 flex-1 overflow-y-auto rounded-xl border border-white/[0.07] bg-white/[0.02] px-2 py-1"
                >
                    <p v-if="browseLoading" class="px-2 py-6 text-center text-xs text-white/35">Memuat…</p>
                    <button
                        v-for="entry in visibleBrowseEntries"
                        :key="entry.path"
                        type="button"
                        class="flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left font-mono text-xs transition hover:bg-white/5"
                        :class="
                            entry.is_dir ? 'text-cyan-300' : browseMode === 'server' ? 'text-white/70' : 'text-white/30'
                        "
                        @click="pickBrowseEntry(entry)"
                    >
                        <span>{{ entry.is_dir ? '▸' : '·' }}</span>
                        <span class="truncate">{{ entry.name }}</span>
                    </button>
                    <p
                        v-if="!browseLoading && visibleBrowseEntries.length === 0"
                        class="px-2 py-6 text-center text-xs text-white/30"
                    >
                        Folder kosong.
                    </p>
                </div>
                <p class="mt-3 text-xs text-white/35">
                    {{
                        browseMode === 'server'
                            ? 'Klik folder untuk masuk, klik file untuk memilihnya — atau gunakan folder ini sebagai unduhan folder.'
                            : 'Klik folder untuk masuk, lalu klik “Gunakan direktori ini”.'
                    }}
                </p>
                <div class="mt-4 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="browseMode = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmBrowseDir"
                    >
                        {{ browseMode === 'server' ? 'Gunakan folder ini' : 'Gunakan direktori ini' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
