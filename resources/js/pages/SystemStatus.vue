<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { onMounted, onUnmounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Usage {
    used_mb: number;
    total_mb: number;
    percent: number;
}

interface Metrics {
    cpu: number;
    memory: Usage;
    swap: Usage;
    disk: Usage;
}

interface ServiceStatus {
    name: string;
    active: boolean;
    status: string;
}

interface ProcessRow {
    pid: string;
    name: string;
    cpu: string;
    memory: string;
}

interface NetworkInterface {
    name: string;
    state: string;
    addresses: string[];
}

interface DiskUsage {
    filesystem: string;
    size: string;
    used: string;
    available: string;
    percent: string;
    mount: string;
}

interface Version {
    label: string;
    version: string;
}

interface ListeningPort {
    protocol: string;
    address: string;
    port: string;
    service: string;
}

interface FailedUnit {
    unit: string;
    description: string;
}

interface Props {
    user: string;
    hostname: string;
    uptime: string;
    load: string;
    os: string;
    kernel: string;
    cpuModel: string;
    processCount: number;
    metrics: Metrics;
    disks: DiskUsage[];
    network: NetworkInterface[];
    logins: string[];
    versions: Version[];
    ports: ListeningPort[];
    failed: FailedUnit[];
    processes: ProcessRow[];
    services: ServiceStatus[];
}

const props = defineProps<Props>();

const metrics = ref<Metrics>(props.metrics);
const services = ref<ServiceStatus[]>(props.services);
const processes = ref<ProcessRow[]>(props.processes);
const ports = ref<ListeningPort[]>(props.ports);
const failed = ref<FailedUnit[]>(props.failed);
const live = ref(false);

let timer: ReturnType<typeof setInterval> | null = null;

async function poll() {
    if (document.hidden) return;
    try {
        const response = await fetch('/status/metrics', { headers: { Accept: 'application/json' } });
        if (!response.ok) return;
        const data = (await response.json()) as {
            metrics: Metrics;
            services: ServiceStatus[];
            processes: ProcessRow[];
            ports: ListeningPort[];
            failed: FailedUnit[];
        };
        metrics.value = data.metrics;
        services.value = data.services;
        processes.value = data.processes;
        ports.value = data.ports;
        failed.value = data.failed;
        live.value = true;
    } catch {
        live.value = false;
    }
}

onMounted(() => {
    timer = setInterval(() => void poll(), 3000);
});

onUnmounted(() => {
    if (timer) clearInterval(timer);
});

function barColor(percent: number): string {
    if (percent >= 90) return 'bg-gradient-to-r from-rose-500 to-fuchsia-500';
    if (percent >= 70) return 'bg-gradient-to-r from-amber-400 to-orange-500';
    return 'bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500';
}

const INFO: { label: string; value: string }[] = [
    { label: 'Hos', value: props.hostname },
    { label: 'Sistem operasi', value: props.os },
    { label: 'Kernel', value: props.kernel },
    { label: 'CPU', value: props.cpuModel },
    { label: 'Uptime', value: props.uptime },
    { label: 'Load average', value: props.load },
    { label: 'Proses berjalan', value: String(props.processCount) },
];
</script>

<template>
    <Head title="System and Server Status" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="System and Server Status" subtitle="Sistem">
        <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
            <GlassCard title="CPU">
                <p class="text-3xl font-semibold">{{ metrics.cpu.toFixed(1) }}%</p>
                <div class="mt-3 h-2 overflow-hidden rounded-full bg-white/10">
                    <div
                        class="h-full rounded-full transition-all duration-700"
                        :class="barColor(metrics.cpu)"
                        :style="{ width: `${Math.min(100, metrics.cpu)}%` }"
                    />
                </div>
            </GlassCard>
            <GlassCard title="Memori">
                <p class="text-3xl font-semibold">{{ metrics.memory.percent.toFixed(1) }}%</p>
                <p class="mt-1 text-xs text-white/40">
                    {{ metrics.memory.used_mb }} / {{ metrics.memory.total_mb }} MB
                </p>
                <div class="mt-3 h-2 overflow-hidden rounded-full bg-white/10">
                    <div
                        class="h-full rounded-full transition-all duration-700"
                        :class="barColor(metrics.memory.percent)"
                        :style="{ width: `${Math.min(100, metrics.memory.percent)}%` }"
                    />
                </div>
            </GlassCard>
            <GlassCard title="Swap">
                <p class="text-3xl font-semibold">{{ metrics.swap.percent.toFixed(1) }}%</p>
                <p class="mt-1 text-xs text-white/40">{{ metrics.swap.used_mb }} / {{ metrics.swap.total_mb }} MB</p>
                <div class="mt-3 h-2 overflow-hidden rounded-full bg-white/10">
                    <div
                        class="h-full rounded-full transition-all duration-700"
                        :class="barColor(metrics.swap.percent)"
                        :style="{ width: `${Math.min(100, metrics.swap.percent)}%` }"
                    />
                </div>
            </GlassCard>
            <GlassCard title="Disk (/)">
                <p class="text-3xl font-semibold">{{ metrics.disk.percent.toFixed(1) }}%</p>
                <p class="mt-1 text-xs text-white/40">{{ metrics.disk.used_mb }} / {{ metrics.disk.total_mb }} MB</p>
                <div class="mt-3 h-2 overflow-hidden rounded-full bg-white/10">
                    <div
                        class="h-full rounded-full transition-all duration-700"
                        :class="barColor(metrics.disk.percent)"
                        :style="{ width: `${Math.min(100, metrics.disk.percent)}%` }"
                    />
                </div>
            </GlassCard>
        </div>

        <p class="text-xs text-white/35">
            {{ live ? 'Data langsung (polling 3 detik).' : 'Memuat data langsung…' }}
        </p>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Informasi Sistem">
                <dl class="grid grid-cols-1 gap-x-6 gap-y-3 sm:grid-cols-2">
                    <div v-for="item in INFO" :key="item.label">
                        <dt class="text-[11px] uppercase tracking-wider text-white/35">{{ item.label }}</dt>
                        <dd class="mt-0.5 text-sm text-white/80">{{ item.value }}</dd>
                    </div>
                </dl>
                <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                    Versi perangkat lunak
                </h3>
                <ul class="divide-y divide-white/5 text-xs">
                    <li v-for="v in versions" :key="v.label" class="flex items-center justify-between gap-3 py-2">
                        <span class="text-white/55">{{ v.label }}</span>
                        <span class="font-mono text-white/75">{{ v.version }}</span>
                    </li>
                    <li v-if="versions.length === 0" class="py-3 text-white/30">Tidak ada data versi.</li>
                </ul>
            </GlassCard>

            <GlassCard title="Status Layanan">
                <template #actions>
                    <span class="text-xs text-white/30"
                        >{{ services.filter((s) => s.active).length }}/{{ services.length }} aktif</span
                    >
                </template>
                <ul class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <li
                        v-for="service in services"
                        :key="service.name"
                        class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs"
                        :class="
                            service.active
                                ? 'border-emerald-400/15 bg-emerald-400/[0.06]'
                                : 'border-rose-400/15 bg-rose-400/[0.06]'
                        "
                    >
                        <span class="truncate font-mono text-white/75">{{ service.name }}</span>
                        <span class="shrink-0" :class="service.active ? 'text-emerald-300' : 'text-rose-300'">{{
                            service.status
                        }}</span>
                    </li>
                </ul>
            </GlassCard>
        </div>

        <GlassCard v-if="failed.length > 0" title="Unit Gagal">
            <ul class="divide-y divide-white/5 font-mono text-xs">
                <li v-for="unit in failed" :key="unit.unit" class="flex flex-wrap items-baseline gap-x-3 py-2">
                    <span class="text-rose-300">{{ unit.unit }}</span>
                    <span class="text-white/45">{{ unit.description }}</span>
                </li>
            </ul>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Port yang Didengarkan">
                <div class="max-h-96 overflow-y-auto">
                    <table class="w-full text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Port</th>
                                <th class="px-2 py-2 font-medium">Alamat</th>
                                <th class="px-2 py-2 font-medium">Layanan</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="(port, index) in ports"
                                :key="`${port.address}-${port.port}-${index}`"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td class="px-2 py-2 text-cyan-200">{{ port.port }}</td>
                                <td class="px-2 py-2 text-white/60">{{ port.address }}</td>
                                <td class="px-2 py-2 text-white/50">{{ port.service || '—' }}</td>
                            </tr>
                            <tr v-if="ports.length === 0">
                                <td colspan="3" class="px-2 py-6 text-center text-white/30">Tidak ada data port.</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>

            <GlassCard title="Proses Teratas">
                <div class="max-h-96 overflow-y-auto">
                    <table class="w-full text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">PID</th>
                                <th class="px-2 py-2 font-medium">%CPU</th>
                                <th class="px-2 py-2 font-medium">%MEM</th>
                                <th class="px-2 py-2 font-medium">Proses</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="process in processes"
                                :key="process.pid"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td class="px-2 py-2 text-white/50">{{ process.pid }}</td>
                                <td class="px-2 py-2 text-cyan-300">{{ process.cpu }}</td>
                                <td class="px-2 py-2 text-fuchsia-300/80">{{ process.memory }}</td>
                                <td class="max-w-64 truncate px-2 py-2 text-white/65" :title="process.name">
                                    {{ process.name }}
                                </td>
                            </tr>
                            <tr v-if="processes.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">Tidak ada data proses.</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>
        </div>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Disk">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[520px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Filesystem</th>
                                <th class="px-2 py-2 font-medium">Ukuran</th>
                                <th class="px-2 py-2 font-medium">Terpakai</th>
                                <th class="px-2 py-2 font-medium">Tersedia</th>
                                <th class="px-2 py-2 font-medium">Mount</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="disk in disks" :key="disk.mount" class="transition hover:bg-white/[0.03]">
                                <td class="max-w-44 truncate px-2 py-2 text-white/65" :title="disk.filesystem">
                                    {{ disk.filesystem }}
                                </td>
                                <td class="px-2 py-2 text-white/60">{{ disk.size }}</td>
                                <td class="px-2 py-2 text-white/60">{{ disk.used }} ({{ disk.percent }})</td>
                                <td class="px-2 py-2 text-white/60">{{ disk.available }}</td>
                                <td class="px-2 py-2 text-white/60">{{ disk.mount }}</td>
                            </tr>
                            <tr v-if="disks.length === 0">
                                <td colspan="5" class="px-2 py-6 text-center text-white/30">Tidak ada data disk.</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>

            <GlassCard title="Jaringan">
                <ul class="divide-y divide-white/5 text-xs">
                    <li v-for="iface in network" :key="iface.name" class="py-2.5">
                        <span class="font-mono text-white/80">{{ iface.name }}</span>
                        <span class="ml-2 text-white/35">{{ iface.state }}</span>
                        <span class="mt-0.5 block font-mono text-white/50">{{ iface.addresses.join(' · ') }}</span>
                    </li>
                    <li v-if="network.length === 0" class="py-3 text-white/30">Tidak ada data jaringan.</li>
                </ul>
                <h3 class="mb-2 mt-5 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                    Login terakhir
                </h3>
                <ul class="space-y-1 font-mono text-[11px] text-white/45">
                    <li v-for="(login, index) in logins" :key="index">{{ login }}</li>
                    <li v-if="logins.length === 0" class="text-white/30">Tidak ada riwayat login.</li>
                </ul>
            </GlassCard>
        </div>
    </AppLayout>
</template>
