<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Backup {
    name: string;
    size: number;
    modified: number;
}

interface Props {
    user: string;
    hostname: string;
    backups: Backup[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const form = useForm({
    source_path: '/etc',
    label: '',
});

const presets = ['/etc', '/etc/nginx', '/etc/webmin', '/home'];

const confirmCreate = ref(false);
const showBrowse = ref(false);
const browsePath = ref('/');
const browseParent = ref<string | null>(null);
const browseEntries = ref<{ name: string; path: string; is_dir: boolean }[]>([]);
const browseLoading = ref(false);
const browseError = ref('');

async function loadBrowse(path: string) {
    browseLoading.value = true;
    browseError.value = '';

    try {
        const response = await fetch(`/backups/browse?path=${encodeURIComponent(path)}`, {
            headers: { Accept: 'application/json' },
        });

        if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
        }

        const data = (await response.json()) as {
            path: string;
            parent: string | null;
            entries: { name: string; path: string; is_dir: boolean }[];
        };

        browsePath.value = data.path;
        browseParent.value = data.parent;
        browseEntries.value = data.entries;
    } catch {
        browseError.value = 'Tidak dapat membaca direktori ini.';
        browseEntries.value = [];
    } finally {
        browseLoading.value = false;
    }
}

function openBrowse() {
    showBrowse.value = true;
    void loadBrowse('/');
}

function useBrowsePath() {
    form.source_path = browsePath.value;
    showBrowse.value = false;
}
const deleteTarget = ref<Backup | null>(null);

function formatSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDate(unixSeconds: number): string {
    return unixSeconds > 0 ? new Date(unixSeconds * 1000).toLocaleString('id-ID') : '—';
}

const showBackupLog = ref(false);
const backupLines = ref<string[]>([]);
const backupBusy = ref(false);
const backupPre = ref<HTMLPreElement | null>(null);
let backupSource: EventSource | null = null;

function closeBackupSource() {
    if (backupSource) {
        backupSource.close();
        backupSource = null;
    }
}

function connectBackupLog(name: string) {
    closeBackupSource();
    backupLines.value = [];

    backupSource = new EventSource(`/backups/create-log?name=${encodeURIComponent(name)}`);

    backupSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;

        if (data === '</stream>') {
            closeBackupSource();
            setTimeout(() => router.reload(), 800);
            return;
        }

        backupLines.value.push(data);

        if (backupLines.value.length > 1000) {
            backupLines.value.splice(0, backupLines.value.length - 1000);
        }

        nextTick(() => {
            if (backupPre.value) {
                backupPre.value.scrollTop = backupPre.value.scrollHeight;
            }
        });
    });
}

function closeBackupLog() {
    closeBackupSource();
    showBackupLog.value = false;
}

onUnmounted(closeBackupSource);

async function submitCreate() {
    backupBusy.value = true;

    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const body = new URLSearchParams({
            source_path: form.source_path,
            label: form.label,
        });

        const response = await fetch('/backups/create-live', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body,
        });
        const data = (await response.json()) as { started: boolean; name: string | null; message: string };

        if (!data.started || !data.name) {
            window.alert(data.message);
            return;
        }

        confirmCreate.value = false;
        form.reset('label');
        showBackupLog.value = true;
        connectBackupLog(data.name);
    } catch {
        window.alert('Backup tidak dapat dimulai.');
    } finally {
        backupBusy.value = false;
    }
}

function submitDelete() {
    if (!deleteTarget.value) {
        return;
    }

    router.post(
        '/backups/delete',
        { name: deleteTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="File System Backup" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="File System Backup" subtitle="Backup">
        <GlassCard title="Buat backup baru">
            <form class="space-y-4" @submit.prevent="confirmCreate = true">
                <div>
                    <label class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50" for="source">
                        Path sumber
                    </label>
                    <div class="flex flex-col gap-2 sm:flex-row">
                        <input
                            id="source"
                            v-model="form.source_path"
                            type="text"
                            required
                            placeholder="/etc/nginx"
                            class="glass-input flex-1 font-mono text-xs"
                        />
                        <select
                            class="glass-input font-mono text-xs [&>option]:text-black sm:w-44"
                            @change="form.source_path = ($event.target as HTMLSelectElement).value"
                        >
                            <option value="">Preset…</option>
                            <option v-for="preset in presets" :key="preset" :value="preset">
                                {{ preset }}
                            </option>
                        </select>
                        <button
                            type="button"
                            class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="openBrowse"
                        >
                            Jelajahi…
                        </button>
                    </div>
                    <p v-if="form.errors.source_path" class="mt-1.5 text-xs text-rose-300">
                        {{ form.errors.source_path }}
                    </p>
                    <p class="mt-1.5 text-xs text-white/30">
                        Backup berjalan di background sebagai tar.gz di direktori backup panel.
                    </p>
                </div>

                <div class="flex flex-col gap-2 sm:flex-row sm:items-end">
                    <label class="block flex-1">
                        <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50">
                            Label (opsional)
                        </span>
                        <input
                            v-model="form.label"
                            type="text"
                            placeholder="mis. sebelum-upgrade"
                            class="glass-input text-xs"
                        />
                    </label>
                    <button
                        type="submit"
                        :disabled="form.processing"
                        class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                        {{ form.processing ? 'Memulai…' : 'Buat backup' }}
                    </button>
                </div>
            </form>
        </GlassCard>

        <GlassCard title="Backup yang tersedia">
            <template #actions>
                <span class="text-xs text-white/30"
                    >{{ backups.length }} file · Jadwalkan lewat Cron Jobs bila perlu</span
                >
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">File</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Dibuat</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="backup in backups" :key="backup.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/70">{{ backup.name }}</td>
                            <td class="px-2 py-2.5 text-white/40">{{ formatSize(backup.size) }}</td>
                            <td class="px-2 py-2.5 text-white/40">{{ formatDate(backup.modified) }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <a
                                        :href="`/backups/download/${backup.name}`"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                    >
                                        Unduh
                                    </a>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="deleteTarget = backup"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="backups.length === 0">
                            <td colspan="4" class="px-2 py-6 text-center text-white/30">Belum ada backup.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <div
            v-if="confirmCreate"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmCreate = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat backup?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Direktori <span class="font-mono text-white/80">{{ form.source_path }}</span> akan diarsipkan
                    sebagai tar.gz di background.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmCreate = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        :disabled="backupBusy"
                        @click="submitCreate"
                    >
                        {{ backupBusy ? 'Memulai…' : 'Mulai backup' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus backup?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    File <span class="font-mono text-white/80">{{ deleteTarget.name }}</span> akan dihapus permanen.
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
                        Hapus backup
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="showBrowse"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="showBrowse = false"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">Jelajahi direktori</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="showBrowse = false"
                    >
                        Tutup
                    </button>
                </div>

                <div class="mt-3 flex items-center gap-2">
                    <button
                        v-if="browseParent"
                        type="button"
                        class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="loadBrowse(browseParent!)"
                    >
                        Naik
                    </button>
                    <p
                        class="min-w-0 flex-1 truncate rounded-lg border border-white/10 bg-black/30 px-3 py-2 font-mono text-xs text-white/70"
                    >
                        {{ browsePath }}
                    </p>
                </div>

                <p v-if="browseError" class="mt-3 text-xs text-rose-300">{{ browseError }}</p>
                <p v-else-if="browseLoading" class="mt-3 text-xs text-white/40">Memuat…</p>

                <ul
                    v-else
                    class="glass-scroll mt-3 min-h-0 flex-1 space-y-0.5 overflow-y-auto rounded-2xl border border-white/10 bg-white/[0.03] p-2"
                >
                    <li v-for="entry in browseEntries" :key="entry.path">
                        <button
                            v-if="entry.is_dir"
                            type="button"
                            class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left font-mono text-xs text-white/80 transition hover:bg-white/10"
                            @click="loadBrowse(entry.path)"
                        >
                            <svg
                                class="h-4 w-4 shrink-0 text-indigo-300"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="1.8"
                                aria-hidden="true"
                            >
                                <path
                                    d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"
                                    stroke-linejoin="round"
                                />
                            </svg>
                            <span class="truncate">{{ entry.name }}/</span>
                        </button>
                        <p v-else class="flex items-center gap-2 px-3 py-2 font-mono text-xs text-white/30">
                            <span class="h-4 w-4 shrink-0 text-center">·</span>
                            <span class="truncate">{{ entry.name }}</span>
                        </p>
                    </li>
                    <li v-if="browseEntries.length === 0" class="px-3 py-6 text-center text-xs text-white/30">
                        Direktori kosong atau tidak dapat dibaca.
                    </li>
                </ul>

                <div class="mt-4 flex flex-wrap items-center justify-between gap-2">
                    <p class="text-xs text-white/30">Klik direktori untuk masuk.</p>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="useBrowsePath"
                    >
                        Gunakan path ini
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="showBackupLog"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="closeBackupLog"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">Progres backup</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="closeBackupLog"
                    >
                        Tutup
                    </button>
                </div>
                <p class="mt-1 text-xs text-white/40">File yang diarsipkan, langsung…</p>
                <pre
                    ref="backupPre"
                    class="glass-scroll mt-3 min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                    >{{ backupLines.join('\n') || 'Menunggu output…' }}</pre>
            </section>
        </div>
    </AppLayout>
</template>
