<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';
import { nextTick, onUnmounted, ref, watch, computed } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface DatabaseInfo {
    name: string;
    tables: number;
    views: number;
    indexes: number;
    size_mb: number;
}

interface DumpInfo {
    name: string;
    size: number;
    modified: number;
    has_log: boolean;
}

interface ClusterInfo {
    version: string;
    port: string;
    status: string;
}

interface Props {
    user: string;
    hostname: string;
    clusters: ClusterInfo[];
    selectedCluster: string;
    databases: DatabaseInfo[];
    userCount: number;
    walLevel: string;
    threadsConnected: string;
    dumps: DumpInfo[];
}

const props = defineProps<Props>();

const SYSTEM_DATABASES = ['mysql', 'sys', 'information_schema', 'performance_schema'];

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/databases', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function isSystemDb(name: string): boolean {
    return SYSTEM_DATABASES.includes(name);
}

function formatMb(mb: number): string {
    return `${mb.toFixed(2)} MB`;
}

const COLLATIONS: Record<string, string[]> = {
    utf8mb4: ['utf8mb4_general_ci', 'utf8mb4_unicode_ci', 'utf8mb4_bin'],
    utf8: ['utf8_general_ci', 'utf8_unicode_ci', 'utf8_bin'],
    latin1: ['latin1_swedish_ci', 'latin1_bin'],
    ascii: ['ascii_general_ci', 'ascii_bin'],
    binary: ['binary'],
};

const createDbForm = useForm({ name: '', cluster: props.selectedCluster });

function submitCreateDb() {
    if (!window.confirm(`Buat database "${createDbForm.name}"?`)) {
        return;
    }

    createDbForm.post('/postgres/databases/create', {
        preserveScroll: true,
        onSuccess: () => createDbForm.reset('name'),
    });
}

const alterTarget = ref<DatabaseInfo | null>(null);
const alterForm = useForm({ old_name: '', new_name: '', cluster: props.selectedCluster });

function openAlter(db: DatabaseInfo) {
    alterTarget.value = db;
    alterForm.old_name = db.name;
    alterForm.new_name = db.name;
}

function submitAlter() {
    alterForm.post('/postgres/databases/rename', {
        preserveScroll: true,
        onSuccess: () => {
            alterTarget.value = null;
        },
    });
}

const showBackupLog = ref(false);
const backupLines = ref<string[]>([]);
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

    backupSource = new EventSource(`/postgres/databases/backup-log?name=${encodeURIComponent(name)}`);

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

function viewBackupLog(name: string) {
    showBackupLog.value = true;
    connectBackupLog(name);
}

function closeBackupLog() {
    closeBackupSource();
    showBackupLog.value = false;
}

onUnmounted(closeBackupSource);

async function startBackup(dbName: string) {
    if (!window.confirm(`Backup database "${dbName}" sekarang? Proses berjalan di background.`)) {
        return;
    }

    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const response = await fetch('/postgres/databases/backup', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body: new URLSearchParams({ name: dbName, cluster: props.selectedCluster }),
        });
        const data = (await response.json()) as { started: boolean; name: string | null; message: string };

        if (!data.started || !data.name) {
            window.alert(data.message);
            return;
        }

        showBackupLog.value = true;
        connectBackupLog(data.name);
    } catch {
        window.alert('Backup tidak dapat dimulai.');
    }
}

const deleteDumpTarget = ref<string | null>(null);

function submitDeleteDump() {
    if (!deleteDumpTarget.value) {
        return;
    }

    router.post(
        '/postgres/databases/delete-backup',
        { name: deleteDumpTarget.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteDumpTarget.value = null;
            },
        },
    );
}

function formatBytes(bytes: number): string {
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

const dropDbTarget = ref<string | null>(null);

function submitDropDb() {
    if (!dropDbTarget.value) {
        return;
    }

    router.post(
        '/postgres/databases/drop',
        { name: dropDbTarget.value, cluster: props.selectedCluster },
        {
            preserveScroll: true,
            onSuccess: () => {
                dropDbTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Database" />

    <AppLayout :user="user" :hostname="hostname" title="Database" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <section class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <article class="glass-card p-5">
                <p class="text-[11px] font-medium uppercase tracking-[0.18em] text-white/40">Database</p>
                <p class="mt-2 text-2xl font-semibold tabular-nums">{{ databases.length }}</p>
            </article>
            <article class="glass-card p-5">
                <p class="text-[11px] font-medium uppercase tracking-[0.18em] text-white/40">Pengguna DB</p>
                <p class="mt-2 text-2xl font-semibold tabular-nums">{{ userCount }}</p>
            </article>
            <article class="glass-card p-5">
                <p class="text-[11px] font-medium uppercase tracking-[0.18em] text-white/40">WAL Level</p>
                <p class="mt-2 font-mono text-lg font-semibold text-white/85">{{ walLevel || '—' }}</p>
            </article>
            <article class="glass-card p-5">
                <p class="text-[11px] font-medium uppercase tracking-[0.18em] text-white/40">Koneksi aktif</p>
                <p class="mt-2 text-2xl font-semibold tabular-nums">{{ threadsConnected || '—' }}</p>
            </article>
        </section>

        <GlassCard title="Database">
            <template #actions>
                <span class="text-xs text-white/30">Index = jumlah index unik per database</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Nama</th>
                            <th class="px-2 py-2 font-medium">Tabel</th>
                            <th class="px-2 py-2 font-medium">Views</th>
                            <th class="px-2 py-2 font-medium">Index</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5">
                        <tr v-for="db in databases" :key="db.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 font-mono text-white/80">
                                {{ db.name }}
                                <span
                                    v-if="isSystemDb(db.name)"
                                    class="ml-1 rounded-md border border-white/15 bg-white/5 px-1.5 py-0.5 text-[10px] text-white/40"
                                >
                                    sistem
                                </span>
                            </td>
                            <td class="px-2 py-2.5 font-mono text-white/60">{{ db.tables }}</td>
                            <td class="px-2 py-2.5 font-mono text-white/60">{{ db.views }}</td>
                            <td class="px-2 py-2.5 font-mono text-white/60">{{ db.indexes }}</td>
                            <td class="px-2 py-2.5 font-mono text-white/60">{{ formatMb(db.size_mb) }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        v-if="!isSystemDb(db.name)"
                                        type="button"
                                        class="rounded-md border border-cyan-400/25 bg-cyan-400/10 px-2.5 py-1 text-[11px] font-medium text-cyan-200 transition hover:bg-cyan-400/20"
                                        @click="startBackup(db.name)"
                                    >
                                        Backup
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                        @click="router.get('/postgres/tables', { db: db.name })"
                                    >
                                        Tabel
                                    </button>
                                    <button
                                        v-if="!isSystemDb(db.name)"
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                                        @click="openAlter(db)"
                                    >
                                        Edit
                                    </button>
                                    <button
                                        v-if="!isSystemDb(db.name)"
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="dropDbTarget = db.name"
                                    >
                                        Drop
                                    </button>
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <form class="mt-5 grid gap-3 border-t border-white/10 pt-5 sm:grid-cols-4" @submit.prevent="submitCreateDb">
                <input
                    v-model="createDbForm.name"
                    type="text"
                    required
                    placeholder="nama_database"
                    class="glass-input font-mono text-xs"
                />
                <button
                    type="submit"
                    :disabled="createDbForm.processing"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Buat database
                </button>
                <p v-if="createDbForm.errors.name" class="text-xs text-rose-300 sm:col-span-4">
                    {{ createDbForm.errors.name }}
                </p>
            </form>
        </GlassCard>

        <GlassCard title="Backup Database">
            <template #actions>
                <span class="text-xs text-white/30">{{ dumps.length }} file</span>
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
                        <tr v-for="dump in dumps" :key="dump.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/70">{{ dump.name }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ formatBytes(dump.size) }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ formatDate(dump.modified) }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        v-if="dump.has_log"
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                                        @click="viewBackupLog(dump.name)"
                                    >
                                        Progres
                                    </button>
                                    <a
                                        :href="`/postgres/databases/download?name=${encodeURIComponent(dump.name)}`"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                    >
                                        Unduh
                                    </a>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="deleteDumpTarget = dump.name"
                                    >
                                        Hapus
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="dumps.length === 0">
                            <td colspan="4" class="px-2 py-6 text-center text-white/30">Belum ada backup database.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <div
            v-if="alterTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="alterTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ganti nama database</h2>
                <div class="mt-4">
                    <label class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        >Nama baru</label
                    >
                    <input v-model="alterForm.new_name" type="text" required class="glass-input font-mono text-xs" />
                    <p class="mt-2 text-[11px] text-white/30">
                        Database tidak dapat diganti nama saat ada koneksi aktif.
                    </p>
                </div>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="alterTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="alterForm.processing"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitAlter"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="dropDbTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="dropDbTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Drop database?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Database <span class="font-mono text-white/80">{{ dropDbTarget }}</span> beserta seluruh tabel dan
                    datanya akan dihapus permanen.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="dropDbTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDropDb"
                    >
                        Drop database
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
                    <h2 class="text-lg font-semibold">Progres backup database</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="closeBackupLog"
                    >
                        Tutup
                    </button>
                </div>
                <p class="mt-1 text-xs text-white/40">Output dump langsung…</p>
                <pre
                    ref="backupPre"
                    class="glass-scroll mt-3 min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                    >{{ backupLines.join('\n') || 'Menunggu output…' }}</pre>
            </section>
        </div>

        <div
            v-if="deleteDumpTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteDumpTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus backup?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">{{ deleteDumpTarget }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteDumpTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDeleteDump"
                    >
                        Hapus backup
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
