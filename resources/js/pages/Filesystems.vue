<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Mount {
    filesystem: string;
    fstype: string;
    size: string;
    used: string;
    available: string;
    percent: string;
    mount: string;
    network: boolean;
}

interface FstabEntry {
    spec: string;
    mount: string;
    fstype: string;
    options: string;
    mounted: boolean;
}

interface Props {
    user: string;
    hostname: string;
    mounts: Mount[];
    entries: FstabEntry[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const target = ref<FstabEntry | null>(null);
const action = ref<'mount' | 'unmount'>('mount');

function open(entry: FstabEntry, act: 'mount' | 'unmount') {
    target.value = entry;
    action.value = act;
}

function confirm() {
    if (!target.value) {
        return;
    }

    router.post(
        action.value === 'mount' ? '/filesystems/mount' : '/filesystems/unmount',
        { mountpoint: target.value.mount },
        {
            preserveScroll: true,
            onSuccess: () => {
                target.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Disk and Network File Systems" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Disk & Network File Systems" subtitle="Storage">
        <GlassCard title="File system terpasang">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Filesystem</th>
                            <th class="px-2 py-2 font-medium">Tipe</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Terpakai</th>
                            <th class="px-2 py-2 font-medium">Tersedia</th>
                            <th class="px-2 py-2 font-medium">Pemakaian</th>
                            <th class="px-2 py-2 font-medium">Dipassang di</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="mount in mounts"
                            :key="mount.filesystem + mount.mount"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="max-w-64 truncate px-2 py-2.5 text-white/70" :title="mount.filesystem">
                                {{ mount.filesystem }}
                            </td>
                            <td class="px-2 py-2.5">
                                <span
                                    class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                                    :class="
                                        mount.network
                                            ? 'border border-cyan-400/25 bg-cyan-400/10 text-cyan-300'
                                            : 'border border-white/15 bg-white/5 text-white/50'
                                    "
                                >
                                    {{ mount.fstype }}
                                </span>
                            </td>
                            <td class="px-2 py-2.5 text-white/60">{{ mount.size }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ mount.used }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ mount.available }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ mount.percent }}</td>
                            <td class="px-2 py-2.5 text-white/70">{{ mount.mount }}</td>
                        </tr>
                        <tr v-if="mounts.length === 0">
                            <td colspan="7" class="px-2 py-6 text-center text-white/30">Tidak ada data mount.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <GlassCard title="Entri /etc/fstab">
            <template #actions>
                <span class="text-xs text-white/30">Mount/unmount hanya untuk entri fstab (bukan root)</span>
            </template>
            <ul class="space-y-2">
                <li
                    v-for="entry in entries"
                    :key="entry.spec + entry.mount"
                    class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4 transition hover:border-white/20"
                >
                    <div class="flex flex-wrap items-center justify-between gap-3">
                        <div class="min-w-0">
                            <p class="truncate font-mono text-xs text-white/80">{{ entry.spec }} → {{ entry.mount }}</p>
                            <p class="mt-1 font-mono text-[11px] text-white/35">
                                {{ entry.fstype }} · {{ entry.options }}
                            </p>
                        </div>
                        <div class="flex shrink-0 items-center gap-1.5">
                            <span
                                class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                                :class="
                                    entry.mounted
                                        ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                        : 'border border-white/15 bg-white/5 text-white/40'
                                "
                            >
                                {{ entry.mounted ? 'terpasang' : 'tidak terpasang' }}
                            </span>
                            <template v-if="entry.mount !== '/'">
                                <button
                                    v-if="!entry.mounted"
                                    type="button"
                                    class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                                    @click="open(entry, 'mount')"
                                >
                                    Mount
                                </button>
                                <button
                                    v-else
                                    type="button"
                                    class="rounded-md border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] font-medium text-amber-300 transition hover:bg-amber-400/20"
                                    @click="open(entry, 'unmount')"
                                >
                                    Unmount
                                </button>
                            </template>
                        </div>
                    </div>
                </li>
                <li v-if="entries.length === 0" class="py-3 text-sm text-white/30">Tidak ada entri fstab.</li>
            </ul>
        </GlassCard>

        <div
            v-if="target"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="target = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ action === 'mount' ? 'Mount' : 'Unmount' }} file system?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    <span class="font-mono text-white/80">{{ target.spec }}</span> pada
                    <span class="font-mono text-white/80">{{ target.mount }}</span> akan
                    {{ action === 'mount' ? 'dipasang' : 'dilepas' }}.
                    <span v-if="action === 'unmount'">Pastikan tidak ada proses yang memakai mount point ini.</span>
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
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirm"
                    >
                        {{ action === 'mount' ? 'Mount' : 'Unmount' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
