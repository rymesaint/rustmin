<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface ProcessRow {
    pid: number;
    user: string;
    cpu: string;
    memory: string;
    stat: string;
    command: string;
}

interface Props {
    user: string;
    hostname: string;
    processes: ProcessRow[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);

const search = ref('');

type SortKey = 'cpu' | 'memory' | 'pid' | 'user' | 'command';
type SortDir = 'desc' | 'asc';

const sortKey = ref<SortKey>('cpu');
const sortDir = ref<SortDir>('desc');
const target = ref<ProcessRow | null>(null);
const signal = ref<'TERM' | 'KILL'>('TERM');

const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();
    if (!query) {
        return props.processes;
    }

    return props.processes.filter(
        (p) =>
            p.command.toLowerCase().includes(query) ||
            p.user.toLowerCase().includes(query) ||
            String(p.pid).includes(query),
    );
});

const sorted = computed(() => {
    const dir = sortDir.value === 'desc' ? -1 : 1;
    const key = sortKey.value;

    return [...filtered.value].sort((a, b) => {
        let result: number;

        switch (key) {
            case 'cpu':
                result = Number.parseFloat(a.cpu) - Number.parseFloat(b.cpu);
                break;
            case 'memory':
                result = Number.parseFloat(a.memory) - Number.parseFloat(b.memory);
                break;
            case 'pid':
                result = a.pid - b.pid;
                break;
            case 'user':
                result = a.user.localeCompare(b.user);
                break;
            default:
                result = a.command.localeCompare(b.command);
                break;
        }

        return result * dir;
    });
});

function toggleDir() {
    sortDir.value = sortDir.value === 'desc' ? 'asc' : 'desc';
}

function openKill(process: ProcessRow, sig: 'TERM' | 'KILL') {
    target.value = process;
    signal.value = sig;
}

function confirmKill() {
    if (!target.value) {
        return;
    }

    router.post(
        '/processes/kill',
        { pid: target.value.pid, signal: signal.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                target.value = null;
            },
        },
    );
}

function cpuClass(value: string): string {
    const cpu = Number.parseFloat(value);
    if (cpu >= 50) {
        return 'text-rose-300';
    }
    if (cpu >= 10) {
        return 'text-amber-300';
    }
    return 'text-cyan-300/80';
}
</script>

<template>
    <Head title="Running Processes" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Running Processes" subtitle="Proses">
        <GlassCard title="Proses berjalan">
            <template #actions>
                <span class="text-xs text-white/30">{{ sorted.length }} proses</span>
            </template>

            <div class="mb-4 flex flex-wrap items-end gap-3">
                <input
                    v-model="search"
                    type="search"
                    placeholder="Cari PID, pengguna, atau perintah…"
                    class="glass-input w-full sm:w-72"
                />
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Urutkan</span>
                    <select v-model="sortKey" class="glass-input w-40 text-xs font-mono">
                        <option value="cpu">%CPU</option>
                        <option value="memory">%MEM</option>
                        <option value="pid">PID</option>
                        <option value="user">Pengguna</option>
                        <option value="command">Perintah</option>
                    </select>
                </label>
                <button
                    type="button"
                    class="rounded-xl border border-white/10 bg-white/5 px-3 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="toggleDir"
                >
                    {{ sortDir === 'desc' ? 'Tertinggi → Terendah' : 'Terendah → Tertinggi' }}
                </button>
                <span class="pb-2.5 text-xs text-white/30">{{ sorted.length }} proses</span>
            </div>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[760px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">PID</th>
                            <th class="px-2 py-2 font-medium">Pengguna</th>
                            <th class="px-2 py-2 font-medium">%CPU</th>
                            <th class="px-2 py-2 font-medium">%MEM</th>
                            <th class="px-2 py-2 font-medium">STAT</th>
                            <th class="px-2 py-2 font-medium">Perintah</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="process in sorted" :key="process.pid" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2 text-white/50">{{ process.pid }}</td>
                            <td class="px-2 py-2 text-white/70">{{ process.user }}</td>
                            <td class="px-2 py-2" :class="cpuClass(process.cpu)">{{ process.cpu }}</td>
                            <td class="px-2 py-2 text-fuchsia-300/80">{{ process.memory }}</td>
                            <td class="px-2 py-2 text-white/40">{{ process.stat }}</td>
                            <td class="max-w-md truncate px-2 py-2 text-white/70" :title="process.command">
                                {{ process.command }}
                            </td>
                            <td class="px-2 py-2">
                                <div v-if="process.pid > 1" class="flex justify-end gap-1.5">
                                    <button
                                        type="button"
                                        class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="openKill(process, 'TERM')"
                                    >
                                        Kill
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="openKill(process, 'KILL')"
                                    >
                                        Force Kill
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="sorted.length === 0">
                            <td colspan="7" class="px-2 py-6 text-center text-white/30">
                                Tidak ada proses yang cocok.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <div
            v-if="target"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="target = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ signal === 'KILL' ? 'Force kill' : 'Kill' }} proses?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Sinyal <span class="font-mono text-white/80">{{ signal }}</span> akan dikirim ke proses
                    <span class="font-mono text-white/80">{{ target.pid }}</span>
                    (<span class="font-mono text-white/80">{{ target.command }}</span>).
                    <span v-if="signal === 'KILL'">Force kill tidak memberi kesempatan proses menyimpan data.</span>
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="target = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="confirmKill"
                    >
                        {{ signal === 'KILL' ? 'Force kill' : 'Kirim sinyal' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
