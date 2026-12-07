<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface ProcessInfo {
    id: string;
    user: string;
    host: string;
    db: string;
    command: string;
    time: string;
    state: string;
    info: string;
}

interface ConnectionInfo {
    hostname: string;
    port: string;
    socket: string;
    bind_address: string;
    version: string;
    threads_connected: string;
    max_used_connections: string;
    uptime_seconds: string;
    total_connections: string;
    processes: ProcessInfo[];
}

interface Props {
    user: string;
    hostname: string;
    connection: ConnectionInfo;
}

defineProps<Props>();

function formatUptime(secondsText: string): string {
    const seconds = Number.parseInt(secondsText, 10);
    if (Number.isNaN(seconds)) {
        return secondsText || '—';
    }
    const days = Math.floor(seconds / 86400);
    const hours = Math.floor((seconds % 86400) / 3600);
    return days > 0 ? `${days} hari ${hours} jam` : `${hours} jam`;
}

function testConnection() {
    router.post('/mysql/test-connection', {}, { preserveScroll: true });
}
</script>

<template>
    <Head title="Koneksi Database" />

    <AppLayout :user="user" :hostname="hostname" title="Koneksi Database" subtitle="MariaDB">
        <GlassCard title="Informasi Koneksi">
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Host</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ connection.hostname || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Port / Socket</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">
                        {{ connection.port || '—' }} · {{ connection.socket || '—' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Bind address</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ connection.bind_address || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Versi</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ connection.version || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Koneksi</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">
                        aktif {{ connection.threads_connected || '—' }} · maks terpakai
                        {{ connection.max_used_connections || '—' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Uptime / Total</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">
                        {{ formatUptime(connection.uptime_seconds) }} · {{ connection.total_connections || '—' }}
                    </dd>
                </div>
            </dl>
            <button
                type="button"
                class="mt-4 rounded-xl border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                @click="testConnection"
            >
                Tes koneksi
            </button>
        </GlassCard>

        <GlassCard title="Proses Aktif (SHOW FULL PROCESSLIST)">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[760px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">ID</th>
                            <th class="px-2 py-2 font-medium">Pengguna</th>
                            <th class="px-2 py-2 font-medium">Host</th>
                            <th class="px-2 py-2 font-medium">DB</th>
                            <th class="px-2 py-2 font-medium">Perintah</th>
                            <th class="px-2 py-2 font-medium">Waktu</th>
                            <th class="px-2 py-2 font-medium">State</th>
                            <th class="px-2 py-2 font-medium">Query</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="process in connection.processes"
                            :key="process.id"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="px-2 py-2 text-white/50">{{ process.id }}</td>
                            <td class="px-2 py-2 text-white/70">{{ process.user }}</td>
                            <td class="px-2 py-2 text-white/50">{{ process.host }}</td>
                            <td class="px-2 py-2 text-white/60">{{ process.db || '—' }}</td>
                            <td class="px-2 py-2 text-white/60">{{ process.command }}</td>
                            <td class="px-2 py-2 text-white/50">{{ process.time }}</td>
                            <td class="max-w-48 truncate px-2 py-2 text-white/40" :title="process.state">
                                {{ process.state }}
                            </td>
                            <td class="max-w-64 truncate px-2 py-2 text-white/40" :title="process.info">
                                {{ process.info }}
                            </td>
                        </tr>
                        <tr v-if="connection.processes.length === 0">
                            <td colspan="8" class="px-2 py-6 text-center text-white/30">Tidak ada proses.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>
    </AppLayout>
</template>
