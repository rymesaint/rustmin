<script setup lang="ts">
import { computed } from 'vue';
import { Head, router } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface WalFile {
    name: string;
    size: number;
}

interface WalInfo {
    wal_level: string;
    archive_mode: string;
    max_wal_size: string;
    wal_keep_size: string;
    files: WalFile[];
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
    wal: WalInfo;
}

const props = defineProps<Props>();

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/wal', { cluster: version }, { preserveState: true, preserveScroll: true });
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
</script>

<template>
    <Head title="WAL / Binary Log" />

    <AppLayout :user="user" :hostname="hostname" title="WAL / Binary Log" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <GlassCard title="Write-Ahead Log (WAL)">
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">wal_level</dt>
                    <dd class="mt-2 font-mono text-sm text-white/85">{{ wal.wal_level || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">archive_mode</dt>
                    <dd
                        class="mt-2 font-mono text-sm font-semibold"
                        :class="wal.archive_mode === 'on' ? 'text-emerald-300' : 'text-amber-300'"
                    >
                        {{ wal.archive_mode || '—' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">max_wal_size</dt>
                    <dd class="mt-2 font-mono text-sm text-white/80">{{ wal.max_wal_size || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">wal_keep_size</dt>
                    <dd class="mt-2 font-mono text-sm text-white/80">{{ wal.wal_keep_size || '—' }}</dd>
                </div>
            </dl>
            <p class="mt-4 text-xs leading-relaxed text-white/40">
                Di PostgreSQL, padanan binary logging MariaDB adalah Write-Ahead Log (WAL) dengan `wal_level`
                replica/hot_standby/logical. Nilai saat ini dibaca langsung dari server.
            </p>
        </GlassCard>

        <GlassCard title="Segmen WAL">
            <ul v-if="wal.files.length > 0" class="divide-y divide-white/5 font-mono text-xs">
                <li
                    v-for="file in wal.files"
                    :key="file.name"
                    class="flex justify-between px-2 py-2.5 transition hover:bg-white/[0.03]"
                >
                    <span class="text-white/70">{{ file.name }}</span>
                    <span class="text-white/40">{{ formatBytes(file.size) }}</span>
                </li>
            </ul>
            <p v-else class="text-sm text-white/30">Tidak ada segmen WAL terdaftar.</p>
        </GlassCard>
    </AppLayout>
</template>
