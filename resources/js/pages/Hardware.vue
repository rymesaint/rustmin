<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface DmiSection {
    name: string;
    content: string;
}

interface PciDevice {
    slot: string;
    class: string;
    device: string;
    driver: string;
}

interface UsbDevice {
    bus: string;
    device: string;
    id: string;
    name: string;
}

interface StorageDevice {
    name: string;
    path: string;
    device_type: string;
    size: string;
    model: string;
    serial: string;
    tran: string;
    fstype: string;
    mountpoint: string;
    children: StorageDevice[];
}

interface NetworkInterface {
    name: string;
    state: string;
    mac: string;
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

interface KeyValue {
    key: string;
    value: string;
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
    disks: DiskUsage[];
    sections: DmiSection[];
    pci: PciDevice[];
    usb: UsbDevice[];
    storage: StorageDevice[];
    processors: KeyValue[];
    interfaces: NetworkInterface[];
}

const props = defineProps<Props>();

type HwTab = 'report' | 'pci' | 'usb' | 'storage' | 'network' | 'processors';

const TABS: { id: HwTab; label: string }[] = [
    { id: 'report', label: 'System Report' },
    { id: 'pci', label: 'PCI Devices' },
    { id: 'usb', label: 'USB Devices' },
    { id: 'storage', label: 'Storage Devices' },
    { id: 'network', label: 'Network Interfaces' },
    { id: 'processors', label: 'Processors' },
];

const activeTab = ref<HwTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('hardware-active-tab') as HwTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'report';
        } catch {
            return 'report';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('hardware-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

interface FlatStorage {
    device: StorageDevice;
    depth: number;
}

function flatten(devices: StorageDevice[], depth = 0): FlatStorage[] {
    const out: FlatStorage[] = [];
    for (const device of devices) {
        out.push({ device, depth });
        out.push(...flatten(device.children, depth + 1));
    }
    return out;
}

const flatStorage = computed(() => flatten(props.storage));

const INFO: { label: string; value: string }[] = [
    { label: 'Hostname', value: props.hostname },
    { label: 'Sistem operasi', value: props.os },
    { label: 'Kernel', value: props.kernel },
    { label: 'CPU', value: props.cpuModel },
    { label: 'Uptime', value: props.uptime },
    { label: 'Load average', value: props.load },
    { label: 'Proses berjalan', value: String(props.processCount) },
];
</script>

<template>
    <Head title="Hardware Information" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Hardware Information" subtitle="Sistem">
        <div
            class="glass-scroll flex gap-1 overflow-x-auto rounded-2xl border border-white/10 bg-white/[0.04] p-1.5 backdrop-blur-2xl"
        >
            <button
                v-for="tab in TABS"
                :key="tab.id"
                type="button"
                class="shrink-0 rounded-xl px-3.5 py-2 text-xs font-medium transition"
                :class="
                    activeTab === tab.id
                        ? 'bg-gradient-to-r from-white/15 to-white/[0.05] text-white shadow-lg shadow-black/20'
                        : 'text-white/50 hover:bg-white/5 hover:text-white/80'
                "
                @click="activeTab = tab.id"
            >
                {{ tab.label }}
            </button>
        </div>

        <template v-if="activeTab === 'report'">
            <GlassCard title="Ringkasan Sistem">
                <dl class="grid grid-cols-1 gap-x-6 gap-y-3 sm:grid-cols-2">
                    <div v-for="item in INFO" :key="item.label">
                        <dt class="text-[11px] uppercase tracking-wider text-white/35">{{ item.label }}</dt>
                        <dd class="mt-0.5 text-sm text-white/80">{{ item.value }}</dd>
                    </div>
                </dl>
                <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                    Pemakaian disk
                </h3>
                <ul class="divide-y divide-white/5 font-mono text-xs">
                    <li v-for="disk in disks" :key="disk.mount" class="flex flex-wrap items-baseline gap-x-3 py-1.5">
                        <span class="text-white/70">{{ disk.mount }}</span>
                        <span class="text-white/40">{{ disk.used }} / {{ disk.size }} ({{ disk.percent }})</span>
                    </li>
                    <li v-if="disks.length === 0" class="py-3 text-white/30">Tidak ada data disk.</li>
                </ul>
            </GlassCard>

            <GlassCard v-for="section in sections" :key="section.name" :title="`DMI: ${section.name}`">
                <pre class="glass-editor max-h-80 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed">{{
                    section.content.trim() || '(data DMI tidak tersedia di lingkungan ini)'
                }}</pre>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'pci'">
            <GlassCard title="PCI Devices">
                <template #actions>
                    <span class="text-xs text-white/30">{{ pci.length }} perangkat</span>
                </template>
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[760px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Slot</th>
                                <th class="px-2 py-2 font-medium">Kelas</th>
                                <th class="px-2 py-2 font-medium">Perangkat</th>
                                <th class="px-2 py-2 font-medium">Driver aktif</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="device in pci" :key="device.slot" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-cyan-200">{{ device.slot }}</td>
                                <td class="px-2 py-2.5 text-white/55">{{ device.class }}</td>
                                <td class="px-2 py-2.5 text-white/75">{{ device.device }}</td>
                                <td class="px-2 py-2.5 text-fuchsia-300/80">{{ device.driver || '—' }}</td>
                            </tr>
                            <tr v-if="pci.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada data PCI (lspci).
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'usb'">
            <GlassCard title="USB Devices">
                <template #actions>
                    <span class="text-xs text-white/30">{{ usb.length }} perangkat</span>
                </template>
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[640px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Bus</th>
                                <th class="px-2 py-2 font-medium">Device</th>
                                <th class="px-2 py-2 font-medium">ID</th>
                                <th class="px-2 py-2 font-medium">Nama</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="(device, index) in usb" :key="index" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-white/50">{{ device.bus }}</td>
                                <td class="px-2 py-2.5 text-white/50">{{ device.device }}</td>
                                <td class="px-2 py-2.5 text-cyan-200">{{ device.id }}</td>
                                <td class="px-2 py-2.5 text-white/75">{{ device.name }}</td>
                            </tr>
                            <tr v-if="usb.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada perangkat USB terdeteksi.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'storage'">
            <GlassCard title="Storage Devices">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[820px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Perangkat</th>
                                <th class="px-2 py-2 font-medium">Tipe</th>
                                <th class="px-2 py-2 font-medium">Ukuran</th>
                                <th class="px-2 py-2 font-medium">Model / Serial</th>
                                <th class="px-2 py-2 font-medium">FS</th>
                                <th class="px-2 py-2 font-medium">Mount</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="row in flatStorage"
                                :key="row.device.path"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td
                                    class="px-2 py-2.5 text-white/80"
                                    :style="{ paddingLeft: `${8 + row.depth * 18}px` }"
                                >
                                    {{ row.device.name }}
                                </td>
                                <td class="px-2 py-2.5 text-white/50">{{ row.device.device_type }}</td>
                                <td class="px-2 py-2.5 text-white/60">{{ row.device.size }}</td>
                                <td
                                    class="max-w-64 truncate px-2 py-2.5 text-white/45"
                                    :title="`${row.device.model} ${row.device.serial}`"
                                >
                                    {{ row.device.model || row.device.tran || '—'
                                    }}<span v-if="row.device.serial"> · {{ row.device.serial }}</span>
                                </td>
                                <td class="px-2 py-2.5 text-white/55">{{ row.device.fstype || '—' }}</td>
                                <td class="px-2 py-2.5 text-emerald-300/80">{{ row.device.mountpoint || '—' }}</td>
                            </tr>
                            <tr v-if="flatStorage.length === 0">
                                <td colspan="6" class="px-2 py-6 text-center text-white/30">Tidak ada data storage.</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'network'">
            <GlassCard title="Network Interfaces">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[680px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Antarmuka</th>
                                <th class="px-2 py-2 font-medium">Status</th>
                                <th class="px-2 py-2 font-medium">Alamat</th>
                                <th class="px-2 py-2 font-medium">MAC</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr v-for="iface in interfaces" :key="iface.name" class="transition hover:bg-white/[0.03]">
                                <td class="px-2 py-2.5 text-white/80">{{ iface.name }}</td>
                                <td
                                    class="px-2 py-2.5"
                                    :class="iface.state.toUpperCase() === 'UP' ? 'text-emerald-300' : 'text-white/40'"
                                >
                                    {{ iface.state }}
                                </td>
                                <td class="px-2 py-2.5 text-white/60">{{ iface.addresses.join(' · ') || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/45">{{ iface.mac || '—' }}</td>
                            </tr>
                            <tr v-if="interfaces.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada antarmuka terdeteksi.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'processors'">
            <GlassCard title="Processors (lscpu)">
                <dl class="grid grid-cols-1 gap-x-8 gap-y-2.5 sm:grid-cols-2">
                    <div
                        v-for="entry in processors"
                        :key="entry.key"
                        class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2"
                    >
                        <dt class="text-xs text-white/45">{{ entry.key }}</dt>
                        <dd class="text-right font-mono text-xs text-white/80">{{ entry.value }}</dd>
                    </div>
                    <p v-if="processors.length === 0" class="text-xs text-white/30">Tidak ada data prosesor.</p>
                </dl>
            </GlassCard>
        </template>
    </AppLayout>
</template>
