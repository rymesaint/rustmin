<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import MetricGraph from '@/components/MetricGraph.vue';

interface InterfaceStat {
    name: string;
    rx_bytes: number;
    tx_bytes: number;
    rx_packets: number;
    tx_packets: number;
    rx_rate_kbps: number;
    tx_rate_kbps: number;
}

interface Props {
    user: string;
    hostname: string;
    uptime: string;
    interfaces: InterfaceStat[];
}

const props = defineProps<Props>();

const interfaces = ref<InterfaceStat[]>(props.interfaces);
const history = reactive<Record<string, { rx: number[]; tx: number[] }>>({});

function seedHistory(stats: InterfaceStat[]) {
    for (const stat of stats) {
        if (!history[stat.name]) {
            history[stat.name] = { rx: [stat.rx_rate_kbps], tx: [stat.tx_rate_kbps] };
        }
    }
}

seedHistory(props.interfaces);

async function poll() {
    if (document.hidden) return;
    try {
        const response = await fetch('/bandwidth/metrics', { headers: { Accept: 'application/json' } });
        if (!response.ok) return;
        const data = (await response.json()) as { interfaces: InterfaceStat[] };
        interfaces.value = data.interfaces;
        for (const stat of data.interfaces) {
            if (!history[stat.name]) {
                history[stat.name] = { rx: [], tx: [] };
            }
            history[stat.name].rx.push(stat.rx_rate_kbps);
            history[stat.name].tx.push(stat.tx_rate_kbps);
            if (history[stat.name].rx.length > 60) history[stat.name].rx.shift();
            if (history[stat.name].tx.length > 60) history[stat.name].tx.shift();
        }
    } catch {
        // Pemantauan mencoba lagi pada interval berikutnya.
    }
}

let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
    timer = setInterval(() => void poll(), 2000);
});

onUnmounted(() => {
    if (timer) clearInterval(timer);
});

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    if (bytes < 1024 ** 4) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
    return `${(bytes / 1024 ** 4).toFixed(2)} TB`;
}

function formatRate(kbps: number): string {
    if (kbps < 1024) return `${kbps.toFixed(1)} KB/s`;
    return `${(kbps / 1024).toFixed(2)} MB/s`;
}

const totalRx = computed(() => interfaces.value.reduce((sum, stat) => sum + stat.rx_bytes, 0));
const totalTx = computed(() => interfaces.value.reduce((sum, stat) => sum + stat.tx_bytes, 0));
</script>

<template>
    <Head title="Bandwidth Monitoring" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Bandwidth Monitoring" subtitle="Sistem">
        <div class="grid gap-4 md:grid-cols-3">
            <GlassCard title="Total Masuk (sejak boot)">
                <p class="text-2xl font-semibold text-indigo-200">{{ formatBytes(totalRx) }}</p>
            </GlassCard>
            <GlassCard title="Total Keluar (sejak boot)">
                <p class="text-2xl font-semibold text-fuchsia-200">{{ formatBytes(totalTx) }}</p>
            </GlassCard>
            <GlassCard title="Uptime">
                <p class="text-2xl font-semibold">{{ props.uptime }}</p>
                <p class="mt-1 text-xs text-white/35">Counter reset saat reboot.</p>
            </GlassCard>
        </div>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <template v-for="stat in interfaces" :key="stat.name">
                <MetricGraph
                    :label="`${stat.name} masuk`"
                    :value="formatRate(stat.rx_rate_kbps)"
                    :sub="`total ${formatBytes(stat.rx_bytes)} · ${stat.rx_packets.toLocaleString('id-ID')} paket`"
                    :series="history[stat.name]?.rx ?? []"
                    color="#818cf8"
                />
                <MetricGraph
                    :label="`${stat.name} keluar`"
                    :value="formatRate(stat.tx_rate_kbps)"
                    :sub="`total ${formatBytes(stat.tx_bytes)} · ${stat.tx_packets.toLocaleString('id-ID')} paket`"
                    :series="history[stat.name]?.tx ?? []"
                    color="#e879f9"
                />
            </template>
        </div>

        <GlassCard title="Statistik Antarmuka">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[720px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Antarmuka</th>
                            <th class="px-2 py-2 font-medium">Masuk (total)</th>
                            <th class="px-2 py-2 font-medium">Keluar (total)</th>
                            <th class="px-2 py-2 font-medium">Paket masuk</th>
                            <th class="px-2 py-2 font-medium">Paket keluar</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="stat in interfaces" :key="stat.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ stat.name }}</td>
                            <td class="px-2 py-2.5 text-indigo-200">{{ formatBytes(stat.rx_bytes) }}</td>
                            <td class="px-2 py-2.5 text-fuchsia-200">{{ formatBytes(stat.tx_bytes) }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ stat.rx_packets.toLocaleString('id-ID') }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ stat.tx_packets.toLocaleString('id-ID') }}</td>
                        </tr>
                        <tr v-if="interfaces.length === 0">
                            <td colspan="5" class="px-2 py-6 text-center text-white/30">Tidak ada data antarmuka.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <p class="mt-4 text-xs leading-relaxed text-white/35">
                Kecepatan diukur ulang tiap 2 detik (sampel 0,6 detik di server). Total adalah counter kernel sejak
                boot terakhir — bukan rekap harian/bulanan.
            </p>
        </GlassCard>
    </AppLayout>
</template>
