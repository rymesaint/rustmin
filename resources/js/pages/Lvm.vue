<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface PhysicalVolume {
    name: string;
    vg: string;
    size: string;
    free: string;
    format: string;
}

interface VolumeGroup {
    name: string;
    size: string;
    free: string;
    pv_count: string;
    lv_count: string;
}

interface LogicalVolume {
    name: string;
    vg: string;
    path: string;
    size: string;
    attrs: string;
}

interface Props {
    user: string;
    hostname: string;
    pvs: PhysicalVolume[];
    vgs: VolumeGroup[];
    lvs: LogicalVolume[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

// PV create

const pvDevices = ref('');
const confirmPv = ref(false);

function submitPv() {
    router.post(
        '/lvm/pvcreate',
        {
            devices: pvDevices.value
                .split('\n')
                .map((d) => d.trim())
                .filter(Boolean),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmPv.value = false;
                pvDevices.value = '';
            },
        },
    );
}

// VG create

const vgName = ref('');
const vgDevices = ref('');
const confirmVg = ref(false);

function submitVg() {
    router.post(
        '/lvm/vgcreate',
        {
            name: vgName.value.trim(),
            devices: vgDevices.value
                .split('\n')
                .map((d) => d.trim())
                .filter(Boolean),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmVg.value = false;
                vgName.value = '';
                vgDevices.value = '';
            },
        },
    );
}

// LV create

const lvVg = ref(props.vgs[0]?.name ?? '');
const lvName = ref('');
const lvSizeMb = ref('');
const lvPercent = ref('');
const confirmLv = ref(false);

function submitLv() {
    router.post(
        '/lvm/lvcreate',
        {
            vg: lvVg.value.trim(),
            name: lvName.value.trim(),
            size_mb: lvSizeMb.value.trim(),
            percent: lvPercent.value.trim(),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmLv.value = false;
                lvName.value = '';
                lvSizeMb.value = '';
                lvPercent.value = '';
            },
        },
    );
}

// LV remove / extend, VG remove

const lvRemoveTarget = ref<LogicalVolume | null>(null);
const lvExtendTarget = ref<LogicalVolume | null>(null);
const extendSize = ref('');
const vgRemoveTarget = ref<VolumeGroup | null>(null);

function submitLvRemove() {
    if (!lvRemoveTarget.value) return;
    router.post(
        '/lvm/lvremove',
        { vg: lvRemoveTarget.value.vg, name: lvRemoveTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                lvRemoveTarget.value = null;
            },
        },
    );
}

function submitLvExtend() {
    if (!lvExtendTarget.value) return;
    router.post(
        '/lvm/lvextend',
        { vg: lvExtendTarget.value.vg, name: lvExtendTarget.value.name, size_mb: extendSize.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                lvExtendTarget.value = null;
                extendSize.value = '';
            },
        },
    );
}

function submitVgRemove() {
    if (!vgRemoveTarget.value) return;
    router.post(
        '/lvm/vgremove',
        { name: vgRemoveTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                vgRemoveTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Logical Volume Management" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Logical Volume Management" subtitle="Sistem">
        <GlassCard title="Physical Volumes">
            <template #actions>
                <span class="text-xs text-white/30">{{ pvs.length }} PV</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Perangkat</th>
                            <th class="px-2 py-2 font-medium">VG</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Bebas</th>
                            <th class="px-2 py-2 font-medium">Format</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="pv in pvs" :key="pv.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ pv.name }}</td>
                            <td class="px-2 py-2.5 text-indigo-300">{{ pv.vg || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ pv.size }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ pv.free }}</td>
                            <td class="px-2 py-2.5 text-white/45">{{ pv.format }}</td>
                        </tr>
                        <tr v-if="pvs.length === 0">
                            <td colspan="5" class="px-2 py-6 text-center text-white/30">Belum ada physical volume.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <form
                class="mt-4 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                @submit.prevent="confirmPv = true"
            >
                <label class="block min-w-56 flex-1">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Buat PV dari perangkat (satu per baris)</span
                    >
                    <textarea
                        v-model="pvDevices"
                        rows="2"
                        spellcheck="false"
                        placeholder="/dev/sdb"
                        class="glass-editor resize-y font-mono text-xs"
                    />
                </label>
                <button
                    type="submit"
                    :disabled="!pvDevices.trim()"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Buat PV…
                </button>
            </form>
            <p v-if="errors.devices" class="mt-2 text-xs text-rose-300">{{ errors.devices }}</p>
            <p class="mt-2 text-xs text-white/35">
                Perangkat dengan tanda tangan filesystem selain LVM ditolak helper.
            </p>
        </GlassCard>

        <GlassCard title="Volume Groups">
            <template #actions>
                <span class="text-xs text-white/30">{{ vgs.length }} VG</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">VG</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Bebas</th>
                            <th class="px-2 py-2 font-medium">PV</th>
                            <th class="px-2 py-2 font-medium">LV</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="vg in vgs" :key="vg.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ vg.name }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ vg.size }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ vg.free }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ vg.pv_count }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ vg.lv_count }}</td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="vgRemoveTarget = vg"
                                >
                                    Hapus VG…
                                </button>
                            </td>
                        </tr>
                        <tr v-if="vgs.length === 0">
                            <td colspan="6" class="px-2 py-6 text-center text-white/30">Belum ada volume group.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <form
                class="mt-4 grid gap-3 border-t border-white/10 pt-4 sm:grid-cols-3"
                @submit.prevent="confirmVg = true"
            >
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama VG baru</span>
                    <input
                        v-model="vgName"
                        type="text"
                        placeholder="vgdata"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block sm:col-span-2">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >PV anggota (satu per baris)</span
                    >
                    <textarea
                        v-model="vgDevices"
                        rows="2"
                        spellcheck="false"
                        placeholder="/dev/sdb"
                        class="glass-editor resize-y font-mono text-xs"
                    />
                </label>
                <div class="sm:col-span-3">
                    <button
                        type="submit"
                        :disabled="!vgName.trim() || !vgDevices.trim()"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Buat VG…
                    </button>
                    <p v-if="errors.name" class="mt-2 text-xs text-rose-300">{{ errors.name }}</p>
                </div>
            </form>
        </GlassCard>

        <GlassCard title="Logical Volumes">
            <template #actions>
                <span class="text-xs text-white/30">{{ lvs.length }} LV</span>
            </template>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[680px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Path</th>
                            <th class="px-2 py-2 font-medium">VG</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 font-medium">Atribut</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="lv in lvs" :key="lv.path" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ lv.path }}</td>
                            <td class="px-2 py-2.5 text-indigo-300">{{ lv.vg }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ lv.size }}</td>
                            <td class="px-2 py-2.5 text-white/45">{{ lv.attrs }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        type="button"
                                        class="rounded-md border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] font-medium text-amber-200 transition hover:bg-amber-400/20"
                                        @click="lvExtendTarget = lv"
                                    >
                                        Perbesar…
                                    </button>
                                    <button
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="lvRemoveTarget = lv"
                                    >
                                        Hapus…
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="lvs.length === 0">
                            <td colspan="5" class="px-2 py-6 text-center text-white/30">Belum ada logical volume.</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <form
                class="mt-4 grid gap-3 border-t border-white/10 pt-4 sm:grid-cols-4"
                @submit.prevent="confirmLv = true"
            >
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Volume group</span>
                    <select v-if="vgs.length > 0" v-model="lvVg" class="glass-input font-mono text-xs">
                        <option v-for="vg in vgs" :key="vg.name" :value="vg.name">{{ vg.name }}</option>
                    </select>
                    <input
                        v-else
                        v-model="lvVg"
                        type="text"
                        placeholder="vgdata"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama LV</span>
                    <input
                        v-model="lvName"
                        type="text"
                        placeholder="lvdata"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Ukuran (MB)</span>
                    <input
                        v-model="lvSizeMb"
                        type="text"
                        placeholder="10240"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >atau % ruang bebas</span
                    >
                    <input
                        v-model="lvPercent"
                        type="text"
                        placeholder="100"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <div class="sm:col-span-4">
                    <button
                        type="submit"
                        :disabled="!lvVg.trim() || !lvName.trim() || (!lvSizeMb.trim() && !lvPercent.trim())"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Buat LV…
                    </button>
                </div>
            </form>
        </GlassCard>

        <div
            v-if="confirmPv"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmPv = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat physical volume?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/70">
                    {{
                        pvDevices
                            .split('\n')
                            .map((d) => d.trim())
                            .filter(Boolean)
                            .join(' ')
                    }}
                </p>
                <p class="mt-2 text-sm text-amber-200/80">
                    Label LVM ditulis ke perangkat ini; filesystem lama di atasnya hilang.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmPv = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitPv"
                    >
                        Buat PV
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmVg"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmVg = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat volume group {{ vgName.trim() }}?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/70">
                    {{
                        vgDevices
                            .split('\n')
                            .map((d) => d.trim())
                            .filter(Boolean)
                            .join(' ')
                    }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmVg = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitVg"
                    >
                        Buat VG
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmLv"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmLv = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat logical volume?</h2>
                <p class="mt-2 font-mono text-xs text-white/70">
                    /dev/{{ lvVg.trim() }}/{{ lvName.trim() }}
                    <span v-if="lvSizeMb.trim()"> · {{ lvSizeMb.trim() }} MB</span>
                    <span v-else> · {{ lvPercent.trim() }}% bebas</span>
                </p>
                <p class="mt-2 text-sm text-white/50">
                    Filesystem di atas LV baru harus dibuat manual (mkfs) setelah ini.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmLv = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitLv"
                    >
                        Buat LV
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="lvRemoveTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="lvRemoveTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">Hapus logical volume?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ lvRemoveTarget.path }}</p>
                <p class="mt-2 text-sm text-amber-200/80">LV dan seluruh isinya dihapus permanen.</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="lvRemoveTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitLvRemove"
                    >
                        Hapus LV
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="lvExtendTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="lvExtendTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Perbesar LV</h2>
                <p class="mt-1 font-mono text-xs text-white/60">{{ lvExtendTarget.path }}</p>
                <label class="mt-3 block text-xs font-medium uppercase tracking-wider text-white/50"
                    >Tambahan ukuran (MB)</label
                >
                <input
                    v-model="extendSize"
                    type="text"
                    placeholder="10240"
                    spellcheck="false"
                    class="glass-input mt-1.5 w-40 font-mono text-xs"
                />
                <p class="mt-2 text-xs text-white/40">
                    Filesystem di atasnya harus diperbesar manual setelah ini (resize2fs / xfs_growfs).
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="lvExtendTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="!extendSize.trim()"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitLvExtend"
                    >
                        Perbesar
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="vgRemoveTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="vgRemoveTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">Hapus volume group?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ vgRemoveTarget.name }}</p>
                <p class="mt-2 text-sm text-amber-200/80">
                    VG dihapus paksa termasuk LV di dalamnya. Tindakan ini tidak dapat dibatalkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="vgRemoveTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitVgRemove"
                    >
                        Hapus VG
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
