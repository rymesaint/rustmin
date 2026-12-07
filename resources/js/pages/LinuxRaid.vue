<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface RaidArray {
    name: string;
    path: string;
    level: string;
    state: string;
    devices: string[];
    detail_lines: string[];
}

interface RaidDetail {
    path: string;
    fields: [string, string][];
    raw: string;
}

interface Props {
    user: string;
    hostname: string;
    arrays: RaidArray[];
    details: RaidDetail[];
    scan: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const newName = ref('md0');
const newLevel = ref('raid1');
const newDevices = ref('');
const newSpares = ref('');
const confirmCreate = ref(false);

function submitCreate() {
    router.post(
        '/raid/create',
        {
            name: newName.value.trim(),
            level: newLevel.value,
            devices: newDevices.value
                .split('\n')
                .map((d) => d.trim())
                .filter(Boolean),
            spares: newSpares.value
                .split('\n')
                .map((d) => d.trim())
                .filter(Boolean),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmCreate.value = false;
                newDevices.value = '';
                newSpares.value = '';
            },
        },
    );
}

const stopTarget = ref<RaidArray | null>(null);
const confirmAssemble = ref(false);
const confirmSaveConfig = ref(false);

function submitStop() {
    if (!stopTarget.value) return;
    router.post(
        '/raid/stop',
        { array: stopTarget.value.path },
        {
            preserveScroll: true,
            onSuccess: () => {
                stopTarget.value = null;
            },
        },
    );
}

function detailFor(path: string): RaidDetail | undefined {
    return props.details.find((detail) => detail.path === path);
}

function field(detail: RaidDetail | undefined, key: string): string {
    return detail?.fields.find(([name]) => name.toLowerCase() === key.toLowerCase())?.[1] ?? '';
}
</script>

<template>
    <Head title="Linux RAID" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Linux RAID" subtitle="Sistem">
        <GlassCard title="Array RAID (mdadm)">
            <template #actions>
                <div class="flex gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmAssemble = true"
                    >
                        Assemble dari mdadm.conf…
                    </button>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSaveConfig = true"
                    >
                        Simpan mdadm.conf…
                    </button>
                </div>
            </template>

            <div v-if="arrays.length === 0" class="py-4 text-center text-xs text-white/35">
                Belum ada array RAID aktif di server ini.
            </div>
            <div
                v-for="array in arrays"
                :key="array.path"
                class="mb-4 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4 last:mb-0"
            >
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <p class="font-mono text-sm text-white/85">
                            {{ array.path }}
                            <span
                                v-if="array.level"
                                class="ml-2 rounded-full border border-indigo-400/25 bg-indigo-400/10 px-2 py-0.5 text-[10px] text-indigo-200"
                                >{{ array.level }}</span
                            >
                            <span
                                class="ml-1 rounded-full border px-2 py-0.5 text-[10px]"
                                :class="
                                    array.state === 'active'
                                        ? 'border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                        : 'border-white/10 bg-white/5 text-white/45'
                                "
                                >{{ array.state }}</span
                            >
                        </p>
                        <p class="mt-1 font-mono text-[11px] text-white/40">{{ array.devices.join(' ') }}</p>
                    </div>
                    <button
                        v-if="array.state === 'active'"
                        type="button"
                        class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs font-medium text-rose-300 transition hover:bg-rose-400/20"
                        @click="stopTarget = array"
                    >
                        Stop array…
                    </button>
                </div>
                <dl v-if="detailFor(array.path)" class="mt-4 grid grid-cols-1 gap-x-6 gap-y-2 sm:grid-cols-2">
                    <div
                        v-for="[key, value] in detailFor(array.path)?.fields ?? []"
                        :key="key"
                        class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-1.5"
                    >
                        <dt class="text-[11px] text-white/40">{{ key }}</dt>
                        <dd class="text-right font-mono text-[11px] text-white/75">{{ value }}</dd>
                    </div>
                </dl>
                <p class="mt-3 font-mono text-[11px] text-white/35">{{ array.detail_lines.join(' · ') }}</p>
            </div>

            <details class="mt-2">
                <summary class="cursor-pointer text-xs text-indigo-300">Hasil mdadm --detail --scan…</summary>
                <pre class="glass-editor mt-2 max-h-48 overflow-y-auto whitespace-pre-wrap text-[11px]">{{
                    scan.trim() || '(kosong — tidak ada array)'
                }}</pre>
            </details>
        </GlassCard>

        <GlassCard title="Buat Array Baru">
            <p class="mb-4 text-xs leading-relaxed text-amber-200/80">
                Peringatan: perangkat anggota array akan ditulisi metadata RAID dan isinya hilang. Perangkat yang sudah
                menjadi anggota array atau sedang dipakai ditolak. Jangan gunakan disk sistem.
            </p>
            <form class="grid gap-3 sm:grid-cols-3" @submit.prevent="confirmCreate = true">
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama array</span>
                    <input v-model="newName" type="text" spellcheck="false" class="glass-input font-mono text-xs" />
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Level</span>
                    <select v-model="newLevel" class="glass-input font-mono text-xs">
                        <option value="raid0">RAID 0 (stripe)</option>
                        <option value="raid1">RAID 1 (mirror)</option>
                        <option value="raid5">RAID 5</option>
                        <option value="raid6">RAID 6</option>
                        <option value="raid10">RAID 10</option>
                        <option value="linear">Linear</option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Perangkat anggota (satu per baris)</span
                    >
                    <textarea
                        v-model="newDevices"
                        rows="3"
                        spellcheck="false"
                        placeholder="/dev/sdb&#10;/dev/sdc"
                        class="glass-editor resize-y font-mono text-xs"
                    />
                </label>
                <label class="block sm:col-span-3">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Hot spares (opsional, satu per baris)</span
                    >
                    <textarea
                        v-model="newSpares"
                        rows="2"
                        spellcheck="false"
                        placeholder="/dev/sdd"
                        class="glass-editor resize-y font-mono text-xs"
                    />
                </label>
                <div class="sm:col-span-3">
                    <button
                        type="submit"
                        :disabled="!newName.trim() || !newDevices.trim()"
                        class="rounded-xl bg-gradient-to-r from-rose-500 to-amber-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Buat array…
                    </button>
                    <p v-if="errors.name" class="mt-2 text-xs text-rose-300">{{ errors.name }}</p>
                </div>
            </form>
        </GlassCard>

        <div
            v-if="confirmCreate"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmCreate = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold text-rose-200">Buat array RAID?</h2>
                <p class="mt-2 font-mono text-xs leading-relaxed text-white/70">
                    mdadm --create /dev/{{ newName.trim() }} --level={{ newLevel }} --raid-devices={{
                        newDevices.split('\n').filter((d) => d.trim()).length
                    }}
                    {{
                        newDevices
                            .split('\n')
                            .map((d) => d.trim())
                            .filter(Boolean)
                            .join(' ')
                    }}
                </p>
                <p class="mt-2 text-sm leading-relaxed text-amber-200/80">
                    Isi perangkat-perangkat ini akan hilang. Array mulai disinkronkan segera setelah dibuat.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmCreate = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitCreate"
                    >
                        Buat array
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="stopTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="stopTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Stop array?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Array <span class="font-mono text-white/80">{{ stopTarget.path }}</span> dihentikan. Filesystem di
                    atasnya menjadi tidak tersedia sampai array dirakit lagi.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="stopTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitStop"
                    >
                        Stop array
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmAssemble"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAssemble = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Assemble array?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Menjalankan <span class="font-mono text-white/80">mdadm --assemble --scan</span> untuk merakit array
                    dari /etc/mdadm/mdadm.conf.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmAssemble = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="
                            router.post(
                                '/raid/assemble',
                                {},
                                {
                                    preserveScroll: true,
                                    onSuccess: () => {
                                        confirmAssemble = false;
                                    },
                                },
                            )
                        "
                    >
                        Assemble
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmSaveConfig"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSaveConfig = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan mdadm.conf?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Hasil <span class="font-mono text-white/80">mdadm --detail --scan</span> ditulis ke
                    /etc/mdadm/mdadm.conf agar array terrakit saat boot.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSaveConfig = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="
                            router.post(
                                '/raid/save-config',
                                {},
                                {
                                    preserveScroll: true,
                                    onSuccess: () => {
                                        confirmSaveConfig = false;
                                    },
                                },
                            )
                        "
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
