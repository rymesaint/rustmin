<script setup lang="ts">
import { computed } from 'vue';
import { Head, router } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface SslInfo {
    have_ssl: string;
    ca: string;
    cert: string;
    key: string;
    cipher: string;
    tls_min: string;
    cert_expiry: string;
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
    ssl: SslInfo;
}

const props = defineProps<Props>();

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/ssl', { cluster: version }, { preserveState: true, preserveScroll: true });
}
</script>

<template>
    <Head title="SSL Database" />

    <AppLayout :user="user" :hostname="hostname" title="SSL Certificate" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <GlassCard title="SSL Certificate">
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Status SSL</dt>
                    <dd
                        class="mt-2 font-mono text-sm font-semibold"
                        :class="ssl.have_ssl === 'on' ? 'text-emerald-300' : 'text-amber-300'"
                    >
                        {{ ssl.have_ssl || '—' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">TLS minimum</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ ssl.tls_min || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Sertifikat server</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">{{ ssl.cert || '— (tidak diatur)' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Berlaku sampai</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ ssl.cert_expiry || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">CA</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">{{ ssl.ca || '— (tidak diatur)' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Status</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">
                        {{ ssl.have_ssl === 'on' ? 'Sertifikat terpasang' : 'Nonaktif' }}
                    </dd>
                </div>
            </dl>
            <p v-if="ssl.have_ssl !== 'YES'" class="mt-4 text-xs leading-relaxed text-white/40">
                SSL PostgreSQL saat ini nonaktif. Untuk mengaktifkannya, atur `ssl_cert_file` dan `ssl_key_file` di
                postgresql.conf (modul PostgreSQL) lalu restart cluster — lakukan di luar jam sibuk karena restart
                memutus koneksi aplikasi.
            </p>
        </GlassCard>
    </AppLayout>
</template>
