<script setup lang="ts">
import { Head, Link, router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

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

interface TableInfo {
    schema: string;
    name: string;
    table_type: string;
    owner: string;
    size_mb: number;
    rows: number;
    indexes: number;
}

interface ColumnInfo {
    name: string;
    column_type: string;
    nullable: string;
    key: string;
    default: string;
    extra: string;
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
    selectedDb: string | null;
    schema: string;
    tables: TableInfo[];
    selectedTable: string | null;
    columns: ColumnInfo[];
    pk: string[];
    rows: (string | null)[][];
    offset: number;
}

const props = defineProps<Props>();

const viewMode = ref<'data' | 'properties'>('data');

const selectedTableInfo = computed(() => props.tables.find((entry) => entry.name === props.selectedTable));

const dbOptions = props.databases.map((db) => ({ value: db.name, label: db.name }));
const tableOptions = props.tables.map((table) => ({ value: table.name, label: table.name }));

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/data', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function selectDatabase(name: string) {
    router.get('/postgres/data', { db: name }, { preserveState: true, preserveScroll: true });
}

function selectTable(table: string) {
    const entry = props.tables.find((t) => t.name === table);
    router.get(
        '/postgres/data',
        { db: props.selectedDb ?? undefined, schema: entry?.schema ?? props.schema, table },
        { preserveState: true, preserveScroll: true },
    );
}

function changePage(delta: number) {
    router.get(
        '/postgres/data',
        {
            db: props.selectedDb ?? undefined,
            schema: props.schema,
            table: props.selectedTable ?? undefined,
            offset: Math.max(0, props.offset + delta),
        },
        { preserveState: true, preserveScroll: true },
    );
}

const editCell = ref<{ column: string; pkColumn: string; pkValue: string } | null>(null);
const cellForm = useForm({
    db: '',
    schema: 'public',
    cluster: props.selectedCluster,
    table: '',
    column: '',
    pk_column: '',
    pk_value: '',
    value: '',
});

function openEditCell(column: string, row: (string | null)[]) {
    if (props.pk.length !== 1 || !props.selectedDb || !props.selectedTable) {
        return;
    }

    const pkColumn = props.pk[0] ?? '';
    const pkIndex = props.columns.findIndex((c) => c.name === pkColumn);
    const columnIndex = props.columns.findIndex((c) => c.name === column);

    if (pkIndex < 0 || columnIndex < 0) {
        return;
    }

    editCell.value = { column, pkColumn, pkValue: row[pkIndex] ?? '' };
    cellForm.db = props.selectedDb;
    cellForm.cluster = props.selectedCluster;
    cellForm.schema = props.schema;
    cellForm.table = props.selectedTable;
    cellForm.column = column;
    cellForm.pk_column = pkColumn;
    cellForm.pk_value = row[pkIndex] ?? '';
    cellForm.value = row[columnIndex] ?? '';
}

function submitCell() {
    cellForm.post('/postgres/tables/update-cell', {
        preserveScroll: true,
        onSuccess: () => {
            editCell.value = null;
        },
    });
}

const deleteRowTarget = ref<{ pkValue: string } | null>(null);

function rowPkValue(row: (string | null)[]): string {
    if (props.pk.length !== 1) {
        return '';
    }
    const index = props.columns.findIndex((c) => c.name === props.pk[0]);
    return index >= 0 ? (row[index] ?? '') : '';
}

function submitDeleteRow() {
    if (!deleteRowTarget.value || props.pk.length !== 1 || !props.selectedDb || !props.selectedTable) {
        return;
    }

    router.post(
        '/postgres/tables/delete-row',
        {
            db: props.selectedDb,
            schema: props.schema,
            table: props.selectedTable,
            pk_column: props.pk[0],
            pk_value: deleteRowTarget.value.pkValue,
            cluster: props.selectedCluster,
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteRowTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Data Tabel" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Data Tabel" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <div class="flex flex-wrap items-end gap-3">
            <label class="block">
                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Database</span>
                <SearchableSelect
                    :model-value="selectedDb ?? ''"
                    :options="dbOptions"
                    placeholder="Cari database…"
                    class="w-64"
                    @update:model-value="selectDatabase"
                />
            </label>
            <label v-if="selectedDb" class="block">
                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Tabel / View</span>
                <SearchableSelect
                    :model-value="selectedTable ?? ''"
                    :options="tableOptions"
                    placeholder="Cari tabel…"
                    class="w-64"
                    @update:model-value="selectTable"
                />
            </label>
            <Link
                v-if="selectedDb"
                :href="`/postgres/tables?db=${encodeURIComponent(selectedDb)}`"
                class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
            >
                Kembali ke daftar tabel
            </Link>
        </div>

        <GlassCard v-if="selectedTable && selectedDb" :title="`Data: ${selectedTable}`">
            <template #actions>
                <div class="flex flex-wrap items-center justify-end gap-2">
                    <div class="flex rounded-lg border border-white/10 bg-white/5 p-0.5 text-[11px]">
                        <button
                            type="button"
                            class="rounded-md px-2.5 py-1 transition"
                            :class="viewMode === 'data' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'"
                            @click="viewMode = 'data'"
                        >
                            Data
                        </button>
                        <button
                            type="button"
                            class="rounded-md px-2.5 py-1 transition"
                            :class="
                                viewMode === 'properties' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'
                            "
                            @click="viewMode = 'properties'"
                        >
                            Properti Kolom
                        </button>
                    </div>
                    <span v-if="viewMode === 'data'" class="text-xs text-white/30">
                        {{
                            pk.length === 1
                                ? `PK: ${pk[0]} — klik sel untuk mengedit`
                                : 'Tanpa PK tunggal — hanya lihat'
                        }}
                    </span>
                </div>
            </template>
            <div v-if="viewMode === 'properties'" class="space-y-4">
                <dl v-if="selectedTableInfo" class="grid gap-3 text-sm sm:grid-cols-3">
                    <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-3">
                        <dt class="text-[11px] uppercase tracking-wider text-white/35">Skema / Jenis</dt>
                        <dd class="mt-1 font-mono text-xs text-white/80">
                            {{ selectedTableInfo.schema }} · {{ selectedTableInfo.table_type }}
                        </dd>
                    </div>
                    <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-3">
                        <dt class="text-[11px] uppercase tracking-wider text-white/35">Owner / Perkiraan baris</dt>
                        <dd class="mt-1 font-mono text-xs text-white/80">
                            {{ selectedTableInfo.owner }} · {{ selectedTableInfo.rows.toLocaleString('id-ID') }}
                        </dd>
                    </div>
                    <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-3">
                        <dt class="text-[11px] uppercase tracking-wider text-white/35">Index / Ukuran</dt>
                        <dd class="mt-1 font-mono text-xs text-white/80">
                            {{ selectedTableInfo.indexes }} · {{ selectedTableInfo.size_mb.toFixed(2) }} MB
                        </dd>
                    </div>
                </dl>

                <div class="overflow-x-auto">
                    <table class="w-full min-w-[640px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Nama Kolom</th>
                                <th class="px-2 py-2 font-medium">Tipe</th>
                                <th class="px-2 py-2 font-medium">Nullable</th>
                                <th class="px-2 py-2 font-medium">Kunci</th>
                                <th class="px-2 py-2 font-medium">Default</th>
                                <th class="px-2 py-2 font-medium">Extra</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="column in columns" :key="column.name" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-white/80">
                                    {{ column.name }}
                                    <span
                                        v-if="column.key === 'PRI'"
                                        class="ml-1 rounded-md border border-amber-400/25 bg-amber-400/10 px-1.5 py-0.5 text-[10px] text-amber-300"
                                        >PK</span
                                    >
                                </td>
                                <td class="px-2 py-2.5 text-white/60">{{ column.column_type }}</td>
                                <td class="px-2 py-2.5 text-white/50">{{ column.nullable }}</td>
                                <td class="px-2 py-2.5 text-white/50">{{ column.key || '—' }}</td>
                                <td class="max-w-56 truncate px-2 py-2.5 text-white/50" :title="column.default">
                                    {{ column.default || '—' }}
                                </td>
                                <td class="px-2 py-2.5 text-white/50">{{ column.extra || '—' }}</td>
                            </tr>
                            <tr v-if="columns.length === 0">
                                <td colspan="6" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada informasi kolom.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </div>

            <div v-else-if="viewMode === 'data'" class="overflow-auto">
                <table class="w-full min-w-max text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th
                                v-for="column in columns"
                                :key="column.name"
                                class="whitespace-nowrap px-2 py-2 font-medium"
                            >
                                {{ column.name }}
                                <span v-if="column.key === 'PRI'" class="text-amber-300">PK</span>
                            </th>
                            <th v-if="pk.length === 1" class="px-2 py-2 font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="(row, rowIndex) in rows" :key="rowIndex" class="transition hover:bg-white/[0.03]">
                            <td v-for="(cell, cellIndex) in row" :key="cellIndex" class="max-w-64 px-2 py-2">
                                <button
                                    v-if="pk.length === 1"
                                    type="button"
                                    class="block max-w-full truncate text-left text-white/70 transition hover:text-white"
                                    :title="cell ?? '(NULL)'"
                                    @click="openEditCell(columns[cellIndex]?.name ?? '', row)"
                                >
                                    {{ cell ?? '(NULL)' }}
                                </button>
                                <span v-else class="block max-w-full truncate text-white/60" :title="cell ?? '(NULL)'">
                                    {{ cell ?? '(NULL)' }}
                                </span>
                            </td>
                            <td v-if="pk.length === 1" class="px-2 py-2">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="deleteRowTarget = { pkValue: rowPkValue(row) }"
                                >
                                    Hapus baris
                                </button>
                            </td>
                        </tr>
                        <tr v-if="rows.length === 0">
                            <td :colspan="columns.length + 1" class="px-2 py-6 text-center text-white/30">
                                Tidak ada baris pada halaman ini.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <div v-if="viewMode === 'data'" class="mt-4 flex items-center gap-2">
                <button
                    type="button"
                    :disabled="offset === 0"
                    class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                    @click="changePage(-100)"
                >
                    Sebelumnya
                </button>
                <button
                    type="button"
                    :disabled="rows.length < 100"
                    class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                    @click="changePage(100)"
                >
                    Berikutnya
                </button>
                <span class="text-xs text-white/30">Offset {{ offset }}</span>
            </div>
        </GlassCard>

        <GlassCard v-else title="Data Tabel">
            <p class="text-sm text-white/40">Pilih database dan tabel di atas untuk melihat isinya.</p>
        </GlassCard>

        <div
            v-if="editCell"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="editCell = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Edit sel</h2>
                <p class="mt-1 font-mono text-xs text-white/40">
                    {{ selectedTable }}.{{ editCell.column }} · {{ editCell.pkColumn }} = {{ editCell.pkValue }}
                </p>
                <textarea v-model="cellForm.value" rows="4" class="glass-editor mt-4 resize-y" />
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="editCell = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="cellForm.processing"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitCell"
                    >
                        Simpan sel
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteRowTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteRowTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus baris?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Baris dengan {{ pk[0] }} =
                    <span class="font-mono text-white/80">{{ deleteRowTarget.pkValue }}</span> akan dihapus permanen.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteRowTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDeleteRow"
                    >
                        Hapus baris
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
