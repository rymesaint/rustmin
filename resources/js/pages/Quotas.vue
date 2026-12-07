<script setup lang="ts">
import { Head, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface QuotaRow {
    user: string;
    blocks_used_kb: number;
    blocks_soft_kb: number;
    blocks_hard_kb: number;
    inodes_used: number;
    inodes_soft: number;
    inodes_hard: number;
}

interface LocalUser {
    username: string;
    uid: number;
}

interface Props {
    user: string;
    hostname: string;
    rows: QuotaRow[];
    users: LocalUser[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const regularUsers = computed(() => props.users.filter((user) => user.uid >= 1000));

const userOptions = computed(() => regularUsers.value.map((user) => ({ value: user.username, label: user.username })));

const form = useForm({
    username: '',
    soft_mb: 0,
    hard_mb: 0,
});

const confirmSave = ref(false);

function formatMb(kb: number): string {
    return kb === 0 ? '∞' : `${(kb / 1024).toFixed(1)} MB`;
}

function usagePercent(used: number, hard: number): number {
    if (hard === 0) {
        return 0;
    }
    return Math.min(100, Math.round((used / hard) * 100));
}

function submit() {
    form.post('/quotas/set', {
        preserveScroll: true,
        onSuccess: () => {
            confirmSave.value = false;
        },
    });
}
</script>

<template>
    <Head title="Disk Quotas" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Disk Quotas" subtitle="Kuota">
        <GlassCard title="Kuota pengguna">
            <template #actions>
                <span class="text-xs text-white/30">Sumber: repquota · 0 = tanpa batas</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Pengguna</th>
                            <th class="px-2 py-2 font-medium">Blok terpakai</th>
                            <th class="px-2 py-2 font-medium">Batas lunak</th>
                            <th class="px-2 py-2 font-medium">Batas keras</th>
                            <th class="px-2 py-2 font-medium">Pemakaian</th>
                            <th class="px-2 py-2 font-medium">Inode terpakai</th>
                            <th class="px-2 py-2 font-medium">Inode lunak / keras</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="row in rows" :key="row.user" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ row.user }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ formatMb(row.blocks_used_kb) }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ formatMb(row.blocks_soft_kb) }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ formatMb(row.blocks_hard_kb) }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex items-center gap-2">
                                    <div class="h-1.5 w-24 overflow-hidden rounded-full bg-white/10">
                                        <div
                                            class="h-full rounded-full"
                                            :class="
                                                usagePercent(row.blocks_used_kb, row.blocks_hard_kb) >= 90
                                                    ? 'bg-rose-400'
                                                    : 'bg-gradient-to-r from-indigo-400 to-fuchsia-400'
                                            "
                                            :style="{
                                                width: `${usagePercent(row.blocks_used_kb, row.blocks_hard_kb)}%`,
                                            }"
                                        />
                                    </div>
                                    <span class="text-white/40"
                                        >{{ usagePercent(row.blocks_used_kb, row.blocks_hard_kb) }}%</span
                                    >
                                </div>
                            </td>
                            <td class="px-2 py-2.5 text-white/50">{{ row.inodes_used.toLocaleString('id-ID') }}</td>
                            <td class="px-2 py-2.5 text-white/50">
                                {{ row.inodes_soft === 0 ? '∞' : row.inodes_soft.toLocaleString('id-ID') }} /
                                {{ row.inodes_hard === 0 ? '∞' : row.inodes_hard.toLocaleString('id-ID') }}
                            </td>
                        </tr>
                        <tr v-if="rows.length === 0">
                            <td colspan="7" class="px-2 py-6 text-center text-white/30">
                                Tidak ada data kuota. Pastikan filesystem diaktifkan dengan usrquota.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <GlassCard title="Atur kuota">
            <form class="grid gap-4 sm:grid-cols-3" @submit.prevent="confirmSave = true">
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        >Pengguna</span
                    >
                    <SearchableSelect v-model="form.username" :options="userOptions" placeholder="Pilih pengguna…" />
                </label>
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        >Batas lunak (MB)</span
                    >
                    <input
                        v-model.number="form.soft_mb"
                        type="number"
                        min="0"
                        step="1"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block">
                    <span class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        >Batas keras (MB)</span
                    >
                    <input
                        v-model.number="form.hard_mb"
                        type="number"
                        min="0"
                        step="1"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <div class="flex flex-wrap items-center gap-3 sm:col-span-3">
                    <button
                        type="submit"
                        :disabled="form.processing || !form.username"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-40"
                    >
                        Terapkan kuota
                    </button>
                    <span class="text-xs text-white/30"
                        >0 berarti tanpa batas. Batas inode tidak diubah oleh form ini.</span
                    >
                </div>
            </form>
            <p v-if="form.errors.username" class="mt-2 text-xs text-rose-300">{{ form.errors.username }}</p>
            <p v-if="form.errors.hard_mb" class="mt-2 text-xs text-rose-300">{{ form.errors.hard_mb }}</p>
        </GlassCard>

        <div
            v-if="confirmSave"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSave = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan kuota?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Kuota <span class="font-mono text-white/80">{{ form.username }}</span> akan diatur ke lunak
                    <span class="text-white/80">{{ form.soft_mb }} MB</span> dan keras
                    <span class="text-white/80">{{ form.hard_mb }} MB</span>.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSave = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="form.processing"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submit"
                    >
                        {{ form.processing ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
