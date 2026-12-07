<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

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
    modules: ModuleDef[];
    awstats_domains: string[];
}

defineProps<Props>();
</script>

<template>
    <Head title="Server Modules" />

    <AppLayout :user="user" :hostname="hostname" title="Server Modules" subtitle="Layanan Server">
        <div class="grid items-start gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <Link
                v-for="module in modules"
                :key="module.id"
                :href="`/servers/${module.id}`"
                class="glass-card group p-5 transition hover:border-white/25"
            >
                <div class="flex items-start justify-between gap-3">
                    <h2 class="font-semibold leading-snug">{{ module.label }}</h2>
                    <span
                        class="flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px]"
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
                            :class="
                                module.active ? 'bg-emerald-400' : module.installed ? 'bg-amber-400' : 'bg-white/25'
                            "
                        />
                        {{ !module.installed ? 'Belum Setup' : module.status }}
                    </span>
                </div>
                <p class="mt-2 truncate font-mono text-xs text-white/35">
                    {{ module.unit || 'tanpa unit' }}<span v-if="module.version"> · v{{ module.version }}</span>
                </p>
                <p class="mt-1 text-xs text-white/30">{{ module.files.length }} file konfigurasi</p>
                <p class="mt-3 text-xs font-medium text-indigo-300 transition group-hover:text-indigo-200">
                    Buka konfigurasi →
                </p>
            </Link>

            <Link href="/awstats" class="glass-card group p-5 transition hover:border-white/25">
                <div class="flex items-start justify-between gap-3">
                    <h2 class="font-semibold leading-snug">AWStats Reporting</h2>
                    <span
                        class="shrink-0 rounded-full border border-white/15 bg-white/5 px-2.5 py-1 text-[11px] text-white/50"
                    >
                        laporan
                    </span>
                </div>
                <p class="mt-2 truncate font-mono text-xs text-white/35">awstats</p>
                <p class="mt-1 text-xs text-white/30">{{ awstats_domains.length }} domain terkonfigurasi</p>
                <p class="mt-3 text-xs font-medium text-indigo-300 transition group-hover:text-indigo-200">
                    Buka laporan →
                </p>
            </Link>
        </div>
    </AppLayout>
</template>
