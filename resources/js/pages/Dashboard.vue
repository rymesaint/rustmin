<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import MetricGraph from '@/components/MetricGraph.vue';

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

interface Process {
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

interface UpdateSummary {
    total: number;
    security: number;
}

interface PackageUpdate {
    name: string;
    current: string;
    candidate: string;
    suite: string;
    security: boolean;
}

interface Props {
    name: string;
    user: string;
    hostname: string;
    ipAddress: string;
    uptime: string;
    load: string;
    os: string;
    kernel: string;
    cpuModel: string;
    metrics: Metrics;
    processCount: number;
    processes: Process[];
    network: NetworkInterface[];
    disks: DiskUsage[];
    logins: string[];
    versions: Version[];
    updates: UpdateSummary;
    packages: PackageUpdate[];
    services: ServiceStatus[];
    domains: string[];
    virtualminAvailable: boolean;
}

interface ServiceStatus {
    name: string;
    active: boolean;
    status: string;
}

type ServiceFilter = 'all' | 'active' | 'inactive';

const props = defineProps<Props>();

const serviceFilter = ref<ServiceFilter>('all');
const serviceSearch = ref('');

const activeServices = computed(() => props.services.filter((service) => service.active).length);
const inactiveServices = computed(() => props.services.length - activeServices.value);

const filteredServices = computed(() => {
    const query = serviceSearch.value.trim().toLowerCase();

    return props.services.filter((service) => {
        if (serviceFilter.value === 'active' && !service.active) {
            return false;
        }

        if (serviceFilter.value === 'inactive' && service.active) {
            return false;
        }

        return query === '' || service.name.toLowerCase().includes(query);
    });
});

const metrics = ref<Metrics>(props.metrics);
const history = reactive({
    cpu: [props.metrics.cpu],
    memory: [props.metrics.memory.percent],
    swap: [props.metrics.swap.percent],
    disk: [props.metrics.disk.percent],
});

let timer: number | undefined;

const graphs = computed(() => [
    {
        key: 'cpu',
        label: 'CPU',
        value: `${metrics.value.cpu.toFixed(1)}%`,
        sub: props.cpuModel,
        color: '#818cf8',
        series: history.cpu,
    },
    {
        key: 'memory',
        label: 'RAM',
        value: `${metrics.value.memory.percent}%`,
        sub: usageText(metrics.value.memory),
        color: '#22d3ee',
        series: history.memory,
    },
    ...(metrics.value.swap.total_mb > 0
        ? [
              {
                  key: 'swap',
                  label: 'Virtual memory',
                  value: `${metrics.value.swap.percent}%`,
                  sub: usageText(metrics.value.swap),
                  color: '#e879f9',
                  series: history.swap,
              },
          ]
        : []),
    {
        key: 'disk',
        label: 'Disk lokal',
        value: `${metrics.value.disk.percent}%`,
        sub: usageText(metrics.value.disk),
        color: '#34d399',
        series: history.disk,
    },
]);

function usageText(usage: Usage): string {
    return `${usage.used_mb} MB / ${usage.total_mb} MB`;
}

function serviceControl(service: ServiceStatus, action: string) {
    const message =
        action === 'stop'
            ? `Stop layanan "${service.name}"? Website dan layanan terkait mungkin berhenti merespons.`
            : `${capitalize(action)} layanan "${service.name}"?`;

    if (!window.confirm(message)) {
        return;
    }

    router.post(`/services/${service.name}/control`, { action });
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}

function logout() {
    router.post('/logout');
}

async function poll() {
    // Skip the request while the tab is hidden; the interval resumes
    // automatically when the dashboard is visible again.
    if (document.hidden) {
        return;
    }

    try {
        const response = await fetch('/metrics', { headers: { Accept: 'application/json' } });

        if (!response.ok) {
            return;
        }

        const data = (await response.json()) as Metrics;
        metrics.value = data;

        push(history.cpu, data.cpu);
        push(history.memory, data.memory.percent);
        push(history.swap, data.swap.percent);
        push(history.disk, data.disk.percent);
    } catch {
        // Keep the last known values when a poll fails.
    }
}

function push(series: number[], value: number) {
    series.push(value);

    if (series.length > 60) {
        series.shift();
    }
}

onMounted(() => {
    timer = window.setInterval(poll, 3000);
});

onUnmounted(() => {
    if (timer !== undefined) {
        window.clearInterval(timer);
    }
});
</script>

<template>
    <AppLayout :user="props.user" :hostname="props.hostname" title="Dashboard">
        <div id="dashboard" class="space-y-5">

                    <section id="realtime" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                        <MetricGraph
                            v-for="graph in graphs"
                            :key="graph.key"
                            :label="graph.label"
                            :value="graph.value"
                            :sub="graph.sub"
                            :series="graph.series"
                            :color="graph.color"
                        />
                    </section>

                    <section class="grid items-start gap-4 xl:grid-cols-2">
                        <GlassCard title="Server">
                            <dl class="space-y-1 text-sm">
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Hostname</dt>
                                    <dd class="truncate text-right font-medium text-white/80">{{ hostname }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Alamat IP</dt>
                                    <dd class="truncate text-right font-mono font-medium text-white/80" :title="ipAddress">{{ ipAddress || '—' }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Sistem operasi</dt>
                                    <dd class="truncate text-right font-medium text-white/80">{{ os }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Kernel</dt>
                                    <dd class="truncate text-right font-mono text-xs text-white/80">{{ kernel }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">CPU</dt>
                                    <dd class="truncate text-right font-medium text-white/80">{{ cpuModel }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Uptime</dt>
                                    <dd class="text-right font-medium text-white/80">{{ uptime }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Load average</dt>
                                    <dd class="text-right font-mono text-xs text-white/80">{{ load }}</dd>
                                </div>
                                <div class="flex items-center justify-between gap-4 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                                    <dt class="text-white/40">Proses berjalan</dt>
                                    <dd class="text-right font-medium text-white/80">{{ processCount }}</dd>
                                </div>
                            </dl>
                        </GlassCard>

                        <GlassCard title="Proses teratas">
                            <template #actions>
                                <span class="text-[11px] text-white/30">%CPU / %MEM</span>
                            </template>
                            <ul class="space-y-0.5 font-mono text-xs">
                                <li
                                    v-for="process in processes"
                                    :key="process.pid"
                                    class="flex items-center justify-between gap-3 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]"
                                >
                                    <span class="w-14 shrink-0 text-white/30">{{ process.pid }}</span>
                                    <span class="min-w-0 flex-1 truncate text-white/70">{{ process.name }}</span>
                                    <span class="w-12 text-right text-cyan-300/80">{{ process.cpu }}</span>
                                    <span class="w-12 text-right text-fuchsia-300/80">{{ process.memory }}</span>
                                </li>
                                <li v-if="processes.length === 0" class="px-2 py-3 text-white/30">
                                    Tidak ada data proses.
                                </li>
                            </ul>
                        </GlassCard>

                        <GlassCard id="services" title="Layanan">
                            <template #actions>
                                <div class="ml-auto flex flex-wrap items-center justify-end gap-2">
                                    <input
                                        v-model="serviceSearch"
                                        type="search"
                                        placeholder="Cari layanan…"
                                        class="w-36 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white placeholder-white/25 outline-none transition focus:border-indigo-400/50 focus:bg-white/10 sm:w-44"
                                    />
                                    <div class="flex rounded-lg border border-white/10 bg-white/5 p-0.5 text-[11px]">
                                        <button
                                            type="button"
                                            class="rounded-md px-2.5 py-1 transition"
                                            :class="
                                                serviceFilter === 'all'
                                                    ? 'bg-white/15 text-white'
                                                    : 'text-white/50 hover:text-white'
                                            "
                                            @click="serviceFilter = 'all'"
                                        >
                                            Semua
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md px-2.5 py-1 transition"
                                            :class="
                                                serviceFilter === 'active'
                                                    ? 'bg-emerald-400/20 text-emerald-200'
                                                    : 'text-white/50 hover:text-white'
                                            "
                                            @click="serviceFilter = 'active'"
                                        >
                                            Aktif ({{ activeServices }})
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md px-2.5 py-1 transition"
                                            :class="
                                                serviceFilter === 'inactive'
                                                    ? 'bg-rose-400/20 text-rose-200'
                                                    : 'text-white/50 hover:text-white'
                                            "
                                            @click="serviceFilter = 'inactive'"
                                        >
                                            Mati ({{ inactiveServices }})
                                        </button>
                                    </div>
                                </div>
                            </template>
                            <ul class="grid gap-2 sm:grid-cols-2">
                                <li
                                    v-for="service in filteredServices"
                                    :key="service.name"
                                    class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-3 transition hover:border-white/20 hover:bg-white/[0.05]"
                                >
                                    <div class="flex items-center justify-between gap-3">
                                        <span class="flex min-w-0 items-center gap-2 text-sm text-white/70">
                                            <span
                                                class="h-2 w-2 shrink-0 rounded-full"
                                                :class="
                                                    service.active
                                                        ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.7)]'
                                                        : 'bg-white/20'
                                                "
                                            />
                                            <span class="truncate">{{ service.name }}</span>
                                        </span>
                                        <span class="shrink-0 font-mono text-[11px] text-white/30">{{
                                            service.status
                                        }}</span>
                                    </div>
                                    <div class="mt-2.5 flex flex-wrap gap-1.5 pl-4">
                                        <button
                                            v-if="!service.active"
                                            type="button"
                                            class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                                            @click="serviceControl(service, 'start')"
                                        >
                                            Start
                                        </button>
                                        <button
                                            v-if="service.active"
                                            type="button"
                                            class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                            @click="serviceControl(service, 'stop')"
                                        >
                                            Stop
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                                            @click="serviceControl(service, 'restart')"
                                        >
                                            Restart
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                                            @click="serviceControl(service, 'reload')"
                                        >
                                            Reload
                                        </button>
                                    </div>
                                </li>
                                <li v-if="filteredServices.length === 0" class="px-2 py-3 text-sm text-white/30 sm:col-span-2">
                                    Tidak ada layanan yang cocok.
                                </li>
                            </ul>
                        </GlassCard>

                        <GlassCard id="domains" title="Domain">
                            <template #actions>
                                <span
                                    class="rounded-full px-2.5 py-1 text-[11px]"
                                    :class="
                                        virtualminAvailable
                                            ? 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                                            : 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                                    "
                                >
                                    {{ virtualminAvailable ? 'terhubung' : 'tidak tersedia' }}
                                </span>
                            </template>
                            <div class="flex flex-wrap gap-2">
                                <span
                                    v-for="domain in domains"
                                    :key="domain"
                                    class="rounded-full border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/70 transition hover:border-white/25 hover:bg-white/10 hover:text-white"
                                >
                                    {{ domain }}
                                </span>
                                <span v-if="domains.length === 0" class="text-sm text-white/30">
                                    Belum ada domain yang terbaca.
                                </span>
                            </div>
                        </GlassCard>

                        <GlassCard title="Jaringan">
                            <ul class="space-y-4 text-sm">
                                <li v-for="iface in network" :key="iface.name">
                                    <div class="flex items-center justify-between rounded-xl px-2 py-1">
                                        <span class="flex items-center gap-2 font-medium text-white/70">
                                            <span
                                                class="h-2 w-2 rounded-full"
                                                :class="
                                                    iface.state === 'up'
                                                        ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.7)]'
                                                        : 'bg-white/20'
                                                "
                                            />
                                            {{ iface.name }}
                                        </span>
                                        <span class="text-xs text-white/30">{{ iface.state }}</span>
                                    </div>
                                    <p
                                        v-for="address in iface.addresses"
                                        :key="address"
                                        class="mt-1 pl-6 font-mono text-xs text-white/40"
                                    >
                                        {{ address }}
                                    </p>
                                </li>
                                <li v-if="network.length === 0" class="px-2 text-white/30">Tidak ada data jaringan.</li>
                            </ul>
                        </GlassCard>

                        <GlassCard title="Penggunaan disk">
                            <ul class="space-y-0.5 font-mono text-xs">
                                <li
                                    v-for="disk in disks"
                                    :key="disk.filesystem + disk.mount"
                                    class="flex items-center justify-between gap-3 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]"
                                >
                                    <span class="min-w-0 flex-1 truncate text-white/60">{{ disk.mount }}</span>
                                    <span class="text-white/30">{{ disk.used }} / {{ disk.size }}</span>
                                    <span class="w-10 text-right text-emerald-300/80">{{ disk.percent }}</span>
                                </li>
                                <li v-if="disks.length === 0" class="px-2 py-3 text-white/30">Tidak ada data disk.</li>
                            </ul>
                        </GlassCard>

                        <GlassCard title="Login terakhir">
                            <ul class="space-y-1 overflow-x-auto whitespace-pre font-mono text-xs text-white/50">
                                <li v-for="(line, index) in logins" :key="index">{{ line }}</li>
                                <li v-if="logins.length === 0" class="text-white/30">Tidak ada data login.</li>
                            </ul>
                        </GlassCard>

                        <GlassCard title="Versi software">
                            <ul class="space-y-0.5 text-xs">
                                <li
                                    v-for="version in versions"
                                    :key="version.label"
                                    class="flex items-center justify-between gap-3 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]"
                                >
                                    <span class="shrink-0 text-white/40">{{ version.label }}</span>
                                    <span class="truncate text-right font-mono text-white/60">{{ version.version }}</span>
                                </li>
                                <li v-if="versions.length === 0" class="px-2 py-3 text-white/30">Tidak ada data versi.</li>
                            </ul>
                        </GlassCard>

                        <GlassCard title="Update paket">
                            <template #actions>
                                <span
                                    class="rounded-full px-2.5 py-1 text-[11px]"
                                    :class="
                                        updates.total > 0
                                            ? 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                                            : 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                                    "
                                >
                                    {{ updates.total }} tersedia
                                </span>
                            </template>
                            <p class="text-sm leading-relaxed text-white/60">
                                {{ updates.total }} paket dapat diperbarui, {{ updates.security }} di antaranya dari
                                repositori keamanan.
                            </p>
                            <ul v-if="packages.length > 0" class="mt-3 space-y-0.5 text-xs">
                                <li
                                    v-for="pkg in packages.slice(0, 5)"
                                    :key="pkg.name + pkg.suite"
                                    class="flex items-center justify-between gap-3 rounded-xl px-2 py-1.5 transition hover:bg-white/[0.04]"
                                >
                                    <span class="min-w-0 flex-1 truncate font-mono text-white/60">{{ pkg.name }}</span>
                                    <span
                                        v-if="pkg.security"
                                        class="shrink-0 rounded-md border border-rose-400/25 bg-rose-400/10 px-1.5 py-0.5 text-[10px] font-medium text-rose-300"
                                    >
                                        security
                                    </span>
                                    <span class="shrink-0 font-mono text-white/30">{{ pkg.candidate }}</span>
                                </li>
                            </ul>
                            <div class="mt-3 flex flex-wrap items-center gap-2">
                                <Link
                                    href="/packages"
                                    class="rounded-lg border border-indigo-400/30 bg-indigo-400/10 px-3 py-1.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                >
                                    Lihat semua paket
                                </Link>
                                <span class="text-xs text-white/30">Pembaruan tidak dijalankan otomatis.</span>
                            </div>
                        </GlassCard>
                    </section>

                    <p class="pb-2 text-xs text-white/30">
                        Panel hanya menjalankan aksi yang dikonfirmasi. Perubahan lain dilakukan dari panel sistem.
                    </p>
        </div>
    </AppLayout>
</template>
