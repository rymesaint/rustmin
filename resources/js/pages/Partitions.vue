<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Partition {
    name: string;
    path: string;
    number: number;
    size: string;
    fstype: string;
    label: string;
    mountpoint: string;
}

interface Disk {
    name: string;
    path: string;
    size: string;
    model: string;
    serial: string;
    tran: string;
    partitions: Partition[];
}

interface Props {
    user: string;
    hostname: string;
    disks: Disk[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

// Tabel partisi

const tableLabel = ref<Record<string, string>>({});
const tableConfirm = ref<Disk | null>(null);

function submitTable() {
    if (!tableConfirm.value) return;
    router.post(
        '/partitions/table',
        { disk: tableConfirm.value.path, label: tableLabel.value[tableConfirm.value.path] ?? 'gpt' },
        {
            preserveScroll: true,
            onSuccess: () => {
                tableConfirm.value = null;
            },
        },
    );
}

// Buat partisi

const newStart = ref<Record<string, string>>({});
const newEnd = ref<Record<string, string>>({});
const newFs = ref<Record<string, string>>({});
const createConfirm = ref<Disk | null>(null);

function submitCreate() {
    if (!createConfirm.value) return;
    const disk = createConfirm.value.path;
    router.post(
        '/partitions/create',
        {
            disk,
            fstype: newFs.value[disk] ?? 'none',
            start: newStart.value[disk] ?? '',
            end: newEnd.value[disk] ?? '',
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                createConfirm.value = null;
                newStart.value[disk] = '';
                newEnd.value[disk] = '';
            },
        },
    );
}

// Hapus / format partisi

const deleteTarget = ref<{ disk: Disk; partition: Partition } | null>(null);
const formatTarget = ref<Partition | null>(null);
const formatFs = ref('ext4');

function submitDelete() {
    if (!deleteTarget.value) return;
    router.post(
        '/partitions/delete',
        { disk: deleteTarget.value.disk.path, number: deleteTarget.value.partition.number },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
            },
        },
    );
}

function submitFormat() {
    if (!formatTarget.value) return;
    router.post(
        '/partitions/format',
        { partition: formatTarget.value.path, fstype: formatFs.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                formatTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Partition on Local Disks" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Partition on Local Disks" subtitle="Sistem">
        <GlassCard title="Disk Lokal">
            <p class="text-xs leading-relaxed text-amber-200/80">
                Operasi partisi bersifat destruktif. Helper menolak mengutak-atik disk yang berisi filesystem ter-mount.
                Pembuatan tabel partisi menghapus semua partisi lama pada disk tersebut.
            </p>
            <p v-if="errors.disk" class="mt-2 text-xs text-rose-300">{{ errors.disk }}</p>
            <p v-if="errors.partition" class="mt-2 text-xs text-rose-300">{{ errors.partition }}</p>
        </GlassCard>

        <GlassCard v-for="disk in disks" :key="disk.path" :title="`${disk.path} · ${disk.size}`">
            <template #actions>
                <span class="font-mono text-[11px] text-white/35">
                    {{ disk.model || disk.tran || '' }}<span v-if="disk.serial"> · {{ disk.serial }}</span>
                </span>
            </template>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[720px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">#</th>
                            <th class="px-2 py-2 font-medium">Partisi</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Filesystem</th>
                            <th class="px-2 py-2 font-medium">Label</th>
                            <th class="px-2 py-2 font-medium">Mount</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="part in disk.partitions" :key="part.path" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/45">{{ part.number }}</td>
                            <td class="px-2 py-2.5 text-white/80">{{ part.path }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ part.size }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ part.fstype || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ part.label || '—' }}</td>
                            <td class="px-2 py-2.5 text-emerald-300/80">{{ part.mountpoint || '—' }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        type="button"
                                        class="rounded-md border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] font-medium text-amber-200 transition hover:bg-amber-400/20"
                                        @click="
                                            formatTarget = part;
                                            formatFs = 'ext4';
                                        "
                                    >
                                        Format…
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="deleteTarget = { disk, partition: part }"
                                    >
                                        Hapus…
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="disk.partitions.length === 0">
                            <td colspan="7" class="px-2 py-5 text-center text-white/30">
                                Tidak ada partisi pada disk ini.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div class="mt-5 grid gap-4 border-t border-white/10 pt-4 lg:grid-cols-2">
                <div>
                    <h3 class="mb-2 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Tabel partisi baru
                    </h3>
                    <div class="flex items-end gap-2">
                        <select v-model="tableLabel[disk.path]" class="glass-input w-36 font-mono text-xs">
                            <option value="gpt">GPT</option>
                            <option value="msdos">MBR (msdos)</option>
                        </select>
                        <button
                            type="button"
                            class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="tableConfirm = disk"
                        >
                            Tulis tabel partisi…
                        </button>
                    </div>
                    <p class="mt-2 text-[11px] text-white/35">Menghapus semua partisi lama pada disk ini.</p>
                </div>

                <div>
                    <h3 class="mb-2 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Buat partisi baru
                    </h3>
                    <form class="flex flex-wrap items-end gap-2" @submit.prevent="createConfirm = disk">
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Mulai</span>
                            <input
                                v-model="newStart[disk.path]"
                                type="text"
                                placeholder="0% atau 2048"
                                spellcheck="false"
                                class="glass-input w-28 font-mono text-xs"
                            />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Akhir</span>
                            <input
                                v-model="newEnd[disk.path]"
                                type="text"
                                placeholder="100% atau 2097152"
                                spellcheck="false"
                                class="glass-input w-32 font-mono text-xs"
                            />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Filesystem</span
                            >
                            <select v-model="newFs[disk.path]" class="glass-input w-28 font-mono text-xs">
                                <option value="none">none</option>
                                <option value="ext4">ext4</option>
                                <option value="xfs">xfs</option>
                                <option value="vfat">vfat</option>
                                <option value="swap">swap</option>
                            </select>
                        </label>
                        <button
                            type="submit"
                            :disabled="!(newStart[disk.path] ?? '').trim() || !(newEnd[disk.path] ?? '').trim()"
                            class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-3 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Buat partisi…
                        </button>
                    </form>
                    <p class="mt-2 text-[11px] text-white/35">
                        Posisi: persen disk (0%–100%) atau sektor. Partisi dibuat sebagai primary, lalu diformat bila
                        filesystem dipilih.
                    </p>
                </div>
            </div>
        </GlassCard>

        <GlassCard v-if="disks.length === 0" title="Disk Lokal">
            <p class="py-4 text-center text-xs text-white/30">Tidak ada disk lokal terdeteksi.</p>
        </GlassCard>

        <div
            v-if="tableConfirm"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="tableConfirm = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">
                    Tulis tabel partisi {{ (tableLabel[tableConfirm.path] ?? 'gpt').toUpperCase() }}?
                </h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ tableConfirm.path }}</p>
                <p class="mt-2 text-sm leading-relaxed text-amber-200/80">
                    SELURUH partisi lama pada disk ini akan terhapus. Tindakan ini tidak dapat dibatalkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="tableConfirm = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitTable"
                    >
                        Tulis tabel partisi
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="createConfirm"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="createConfirm = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat partisi?</h2>
                <p class="mt-2 font-mono text-xs leading-relaxed text-white/70">
                    {{ createConfirm.path }} · {{ newStart[createConfirm.path] }} → {{ newEnd[createConfirm.path] }} ·
                    {{ newFs[createConfirm.path] ?? 'none' }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="createConfirm = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitCreate"
                    >
                        Buat partisi
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">Hapus partisi?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">
                    {{ deleteTarget.partition.path }} ({{ deleteTarget.partition.size }})
                </p>
                <p class="mt-2 text-sm text-amber-200/80">Partisi dan isinya dihapus permanen.</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDelete"
                    >
                        Hapus partisi
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="formatTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="formatTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">Format partisi?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ formatTarget.path }}</p>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Filesystem baru</label
                >
                <select v-model="formatFs" class="glass-input mt-1.5 w-40 font-mono text-xs">
                    <option value="ext4">ext4</option>
                    <option value="xfs">xfs</option>
                    <option value="vfat">vfat</option>
                    <option value="swap">swap</option>
                </select>
                <p class="mt-2 text-sm text-amber-200/80">Seluruh isi partisi akan terhapus.</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="formatTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitFormat"
                    >
                        Format
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
