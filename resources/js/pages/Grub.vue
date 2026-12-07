<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface SettingDef {
    directive: string;
    label: string;
    kind: string;
    options: string[];
}

interface Props {
    user: string;
    hostname: string;
    installed: boolean;
    schema: SettingDef[];
    effective: Record<string, string>;
    entries: string[];
    rawContent: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

type GrubTab = 'settings' | 'entries' | 'raw';

const TABS: { id: GrubTab; label: string }[] = [
    { id: 'settings', label: 'Pengaturan' },
    { id: 'entries', label: 'Boot Entries' },
    { id: 'raw', label: 'Edit Config' },
];

const activeTab = ref<GrubTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('grub-active-tab') as GrubTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'settings';
        } catch {
            return 'settings';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('grub-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

const values = reactive<Record<string, string>>({});
for (const def of props.schema) {
    values[def.directive] = props.effective[def.directive] ?? '';
}

const confirmSetting = ref<SettingDef | null>(null);
const settingBusy = ref(false);

function submitSetting() {
    if (!confirmSetting.value) return;
    const directive = confirmSetting.value.directive;
    settingBusy.value = true;
    router.post(
        '/grub/setting',
        { directive, value: values[directive] ?? '' },
        {
            preserveScroll: true,
            onFinish: () => {
                settingBusy.value = false;
                confirmSetting.value = null;
            },
        },
    );
}

const raw = ref(props.rawContent);
const confirmRaw = ref(false);
const rawBusy = ref(false);
const confirmRegenerate = ref(false);

watch(
    () => props.rawContent,
    (value) => {
        raw.value = value;
    },
);

function submitRaw() {
    rawBusy.value = true;
    router.post(
        '/grub/raw-save',
        { content: raw.value },
        {
            preserveScroll: true,
            onFinish: () => {
                rawBusy.value = false;
                confirmRaw.value = false;
            },
        },
    );
}

function submitRegenerate() {
    router.post(
        '/grub/regenerate',
        {},
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmRegenerate.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="GRUB2 Boot Loader" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="GRUB2 Boot Loader" subtitle="Sistem">
        <GlassCard title="GRUB2 Boot Loader">
            <template #actions>
                <span
                    class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px]"
                    :class="
                        installed
                            ? 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                            : 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                    "
                >
                    {{ installed ? 'update-grub tersedia' : 'belum terpasang' }}
                </span>
            </template>
            <p class="text-xs leading-relaxed text-white/40">
                Pengaturan ditulis ke <span class="font-mono text-white/60">/etc/default/grub</span> (cadangan
                .bak.panel-*), lalu <span class="font-mono text-white/60">update-grub</span> dijalankan. Bila gagal,
                perubahan dikembalikan. Jumlah grub.cfg adalah hasil generate — jangan edit langsung di sini.
            </p>
            <button
                type="button"
                class="mt-3 rounded-xl border border-amber-400/25 bg-amber-400/10 px-4 py-2.5 text-xs font-medium text-amber-200 transition hover:bg-amber-400/20"
                @click="confirmRegenerate = true"
            >
                Buat ulang konfigurasi GRUB (update-grub)…
            </button>
        </GlassCard>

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

        <template v-if="activeTab === 'settings'">
            <div class="grid items-start gap-4 xl:grid-cols-2">
                <div
                    v-for="def in schema"
                    :key="def.directive"
                    class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4"
                >
                    <div class="flex flex-wrap items-end justify-between gap-3">
                        <label class="min-w-0 flex-1">
                            <span class="block text-sm font-medium text-white/80">{{ def.label }}</span>
                            <span class="mt-0.5 block font-mono text-[11px] text-white/35">
                                {{ def.directive
                                }}<span v-if="effective[def.directive]">
                                    · saat ini: {{ effective[def.directive] }}</span
                                >
                            </span>
                            <select
                                v-if="def.kind === 'select'"
                                v-model="values[def.directive]"
                                class="glass-input mt-2 font-mono text-xs"
                            >
                                <option value="">(kosongkan)</option>
                                <option v-for="option in def.options" :key="option" :value="option">
                                    {{ option }}
                                </option>
                            </select>
                            <input
                                v-else
                                v-model="values[def.directive]"
                                type="text"
                                spellcheck="false"
                                class="glass-input mt-2 font-mono text-xs"
                            />
                        </label>
                        <button
                            type="button"
                            class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="confirmSetting = def"
                        >
                            Terapkan
                        </button>
                    </div>
                </div>
            </div>
            <p v-if="errors.value" class="text-xs text-rose-300">{{ errors.value }}</p>
        </template>

        <template v-if="activeTab === 'entries'">
            <GlassCard title="Boot Entries (dari grub.cfg)">
                <div class="space-y-1.5 font-mono text-xs">
                    <div
                        v-for="(title, index) in entries"
                        :key="`${index}-${title}`"
                        class="flex items-center gap-3 rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2.5"
                    >
                        <span class="shrink-0 rounded-md bg-white/10 px-2 py-0.5 text-white/60">{{ index }}</span>
                        <span class="truncate text-white/75" :title="title">{{ title }}</span>
                    </div>
                    <p v-if="entries.length === 0" class="py-4 text-center text-white/30">
                        Tidak ada menuentry terdeteksi di grub.cfg.
                    </p>
                </div>
                <p class="mt-3 text-xs text-white/35">
                    Urutan dan isi ditentukan update-grub dari kernel yang terpasang dan /etc/default/grub.
                </p>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'raw'">
            <GlassCard title="Edit /etc/default/grub">
                <textarea v-model="raw" rows="20" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                    <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>
                    <p v-else class="text-xs text-white/30">
                        Disimpan lalu update-grub dijalankan; gagal berarti dikembalikan.
                    </p>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmRaw = true"
                    >
                        Simpan &amp; update-grub
                    </button>
                </div>
            </GlassCard>
        </template>

        <div
            v-if="confirmSetting"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetting = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan pengaturan GRUB?</h2>
                <p class="mt-2 text-sm text-white/50">
                    <span class="font-mono text-white/80">{{ confirmSetting.directive }}</span> =
                    <span class="font-mono text-white/80">{{ values[confirmSetting.directive] || '(dihapus)' }}</span>
                </p>
                <p class="mt-2 text-xs text-white/40">
                    update-grub dijalankan setelah menyimpan. Perubahan berlaku pada boot berikutnya.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSetting = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="settingBusy"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitSetting"
                    >
                        {{ settingBusy ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRaw"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRaw = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan &amp; perbarui GRUB?</h2>
                <p class="mt-2 text-sm text-white/50">
                    /etc/default/grub ditulis lalu update-grub dijalankan. Bila gagal, file asli dipulihkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRaw = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitRaw"
                    >
                        Simpan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRegenerate"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRegenerate = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Jalankan update-grub?</h2>
                <p class="mt-2 text-sm text-white/50">
                    grub.cfg dibuat ulang dari konfigurasi saat ini dan kernel yang terdeteksi.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRegenerate = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-amber-500/25 transition hover:brightness-110"
                        @click="submitRegenerate"
                    >
                        Jalankan update-grub
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
