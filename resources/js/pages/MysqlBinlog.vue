<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface BinlogFile {
    name: string;
    size: number;
}

interface BinlogInfo {
    enabled: boolean;
    format: string;
    expire_days: string;
    max_size: string;
    files: BinlogFile[];
}

interface Props {
    user: string;
    hostname: string;
    binlog: BinlogInfo;
}

defineProps<Props>();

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
    <Head title="Binary Logging" />

    <AppLayout :user="user" :hostname="hostname" title="Binary Logging" subtitle="MariaDB">
        <GlassCard title="Binary Logging">
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Status (log_bin)</dt>
                    <dd
                        class="mt-2 font-mono text-sm font-semibold"
                        :class="binlog.enabled ? 'text-emerald-300' : 'text-amber-300'"
                    >
                        {{ binlog.enabled ? 'ON' : 'OFF' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Format</dt>
                    <dd class="mt-2 font-mono text-sm text-white/80">{{ binlog.format || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Expire (hari)</dt>
                    <dd class="mt-2 font-mono text-sm text-white/80">{{ binlog.expire_days || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Ukuran maks file</dt>
                    <dd class="mt-2 font-mono text-sm text-white/80">{{ binlog.max_size || '—' }}</dd>
                </div>
            </dl>
            <p v-if="!binlog.enabled" class="mt-4 text-xs leading-relaxed text-white/40">
                Binary logging nonaktif di server ini. Aktifkan melalui konfigurasi MariaDB (modul MariaDB →
                50-server.cnf, opsi `log_bin`) lalu restart layanan bila perlu point-in-time recovery.
            </p>
        </GlassCard>

        <GlassCard title="File Binary Log">
            <ul v-if="binlog.files.length > 0" class="divide-y divide-white/5 font-mono text-xs">
                <li
                    v-for="file in binlog.files"
                    :key="file.name"
                    class="flex justify-between px-2 py-2.5 transition hover:bg-white/[0.03]"
                >
                    <span class="text-white/70">{{ file.name }}</span>
                    <span class="text-white/40">{{ formatBytes(file.size) }}</span>
                </li>
            </ul>
            <p v-else class="text-sm text-white/30">Tidak ada file binary log (log_bin nonaktif).</p>
        </GlassCard>
    </AppLayout>
</template>
