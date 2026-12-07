<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import { computed } from 'vue';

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
    name: string;
    table_type: string;
    engine: string;
    size_mb: number;
    rows: number;
    collation: string;
    indexes: number;
}

interface Props {
    user: string;
    hostname: string;
    databases: DatabaseInfo[];
    selectedDb: string | null;
    tables: TableInfo[];
}

const props = defineProps<Props>();

const dbOptions = computed(() => props.databases.map((db) => ({ value: db.name, label: db.name })));

function formatMb(mb: number): string {
    return `${mb.toFixed(2)} MB`;
}

function selectDatabase(name: string) {
    router.get('/mysql/tables', { db: name }, { preserveState: true, preserveScroll: true });
}

function openData(table: string) {
    router.get('/mysql/data', { db: props.selectedDb ?? undefined, table });
}
</script>

<template>
    <Head title="Tabel Database" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Tabel Database" subtitle="MariaDB">
        <GlassCard title="Pilih database">
            <SearchableSelect
                :model-value="selectedDb ?? ''"
                :options="dbOptions"
                placeholder="Cari database…"
                class="w-full sm:w-80"
                @update:model-value="selectDatabase"
            />
        </GlassCard>

        <GlassCard v-if="selectedDb" :title="`Tabel di ${selectedDb}`">
            <template #actions>
                <span class="text-xs text-white/30">{{ tables.length }} objek</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Nama</th>
                            <th class="px-2 py-2 font-medium">Tipe</th>
                            <th class="px-2 py-2 font-medium">Engine</th>
                            <th class="px-2 py-2 font-medium">Baris (perkiraan)</th>
                            <th class="px-2 py-2 font-medium">Index</th>
                            <th class="px-2 py-2 font-medium">Collation</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="table in tables" :key="table.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ table.name }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ table.table_type }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ table.engine || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ table.rows.toLocaleString('id-ID') }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ table.indexes }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ table.collation || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ formatMb(table.size_mb) }}</td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                    @click="openData(table.name)"
                                >
                                    Lihat data
                                </button>
                            </td>
                        </tr>
                        <tr v-if="tables.length === 0">
                            <td colspan="8" class="px-2 py-6 text-center text-white/30">Tidak ada tabel/view.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>
    </AppLayout>
</template>
