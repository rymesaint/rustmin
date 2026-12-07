<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface LogrotateConfig {
    name: string;
    size: number;
    modified: number;
}

interface Props {
    user: string;
    hostname: string;
    configs: LogrotateConfig[];
    selected: string | null;
    content: string;
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const content = ref(props.content);
const selected = ref(props.selected);

const PAGE_SIZE = 10;
const configSearch = ref('');
const configPage = ref(1);

const filteredConfigs = computed(() =>
    props.configs.filter((config) => config.name.toLowerCase().includes(configSearch.value.trim().toLowerCase())),
);

const totalPages = computed(() => Math.max(1, Math.ceil(filteredConfigs.value.length / PAGE_SIZE)));

const pagedConfigs = computed(() => {
    const start = (configPage.value - 1) * PAGE_SIZE;
    return filteredConfigs.value.slice(start, start + PAGE_SIZE);
});

watch(
    () => configSearch.value,
    () => {
        configPage.value = 1;
    },
);

watch(totalPages, (total) => {
    if (configPage.value > total) {
        configPage.value = total;
    }
});

watch(
    () => [props.selected, props.content] as const,
    ([name, value]) => {
        selected.value = name;
        content.value = value;
    },
);

const confirmAction = ref<'save' | 'rotate' | 'delete' | null>(null);

function formatSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    return `${(bytes / 1024).toFixed(1)} KB`;
}

function formatDate(unixSeconds: number): string {
    return unixSeconds > 0 ? new Date(unixSeconds * 1000).toLocaleString('id-ID') : '—';
}

function selectConfig(name: string) {
    router.get('/logrotate', { file: name }, { preserveState: true, preserveScroll: true });
}

function save() {
    if (!selected.value) {
        return;
    }

    router.post(
        '/logrotate/save',
        { name: selected.value, content: content.value },
        { preserveScroll: true, onSuccess: () => (confirmAction.value = null) },
    );
}

function rotate() {
    if (!selected.value) {
        return;
    }

    router.post(
        '/logrotate/rotate',
        { name: selected.value },
        { preserveScroll: true, onSuccess: () => (confirmAction.value = null) },
    );
}

function remove() {
    if (!selected.value) {
        return;
    }

    router.post(
        '/logrotate/delete',
        { name: selected.value },
        { preserveScroll: true, onSuccess: () => (confirmAction.value = null) },
    );
}
</script>

<template>
    <Head title="Log File Rotation" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Log File Rotation" subtitle="Log">
        <div class="grid items-start gap-4 xl:grid-cols-[340px_1fr]">
            <GlassCard title="Konfigurasi">
                <input v-model="configSearch" type="search" placeholder="Cari konfigurasi…" class="glass-input mb-3" />
                <ul class="space-y-1">
                    <li v-for="config in pagedConfigs" :key="config.name">
                        <button
                            type="button"
                            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left text-xs transition"
                            :class="
                                config.name === selected
                                    ? 'border border-white/10 bg-white/10 text-white'
                                    : 'border border-transparent text-white/60 hover:bg-white/5 hover:text-white'
                            "
                            @click="selectConfig(config.name)"
                        >
                            <span class="min-w-0">
                                <span class="block truncate font-mono font-medium">{{ config.name }}</span>
                                <span class="block text-[11px] text-white/30">{{ formatDate(config.modified) }}</span>
                            </span>
                            <span class="shrink-0 font-mono text-white/35">{{ formatSize(config.size) }}</span>
                        </button>
                    </li>
                    <li v-if="filteredConfigs.length === 0" class="px-2 py-3 text-sm text-white/30">
                        Tidak ada konfigurasi yang cocok.
                    </li>
                </ul>

                <div v-if="totalPages > 1" class="mt-4 flex items-center justify-between gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        :disabled="configPage <= 1"
                        @click="configPage--"
                    >
                        Sebelumnya
                    </button>
                    <span class="text-xs text-white/40">Halaman {{ configPage }} dari {{ totalPages }}</span>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        :disabled="configPage >= totalPages"
                        @click="configPage++"
                    >
                        Berikutnya
                    </button>
                </div>
                <p class="mt-3 text-[11px] text-white/30">{{ filteredConfigs.length }} konfigurasi</p>
            </GlassCard>

            <GlassCard :title="selected ? selected : 'Tidak ada pilihan'">
                <template v-if="selected" #actions>
                    <div class="flex flex-wrap gap-1.5">
                        <button
                            type="button"
                            class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-1.5 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                            @click="confirmAction = 'rotate'"
                        >
                            Rotate sekarang
                        </button>
                        <button
                            type="button"
                            class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-3 py-1.5 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="confirmAction = 'delete'"
                        >
                            Hapus
                        </button>
                    </div>
                </template>

                <template v-if="selected">
                    <textarea v-model="content" rows="18" spellcheck="false" class="glass-editor resize-y" />
                    <div class="mt-4 flex items-center justify-between gap-3">
                        <p class="text-xs text-white/30">Disimpan hanya bila lolos validasi `logrotate -d`.</p>
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="confirmAction = 'save'"
                        >
                            Simpan konfigurasi
                        </button>
                    </div>
                </template>
                <p v-else class="text-sm text-white/30">Pilih konfigurasi di daftar kiri.</p>
            </GlassCard>
        </div>

        <div
            v-if="confirmAction"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAction = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">
                    {{
                        confirmAction === 'save'
                            ? 'Simpan konfigurasi?'
                            : confirmAction === 'rotate'
                              ? 'Rotate sekarang?'
                              : 'Hapus konfigurasi?'
                    }}
                </h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    <span v-if="confirmAction === 'save'">
                        Konfigurasi <span class="font-mono text-white/80">{{ selected }}</span> akan disimpan setelah
                        divalidasi dengan `logrotate -d`.
                    </span>
                    <span v-else-if="confirmAction === 'rotate'">
                        Log yang diatur oleh <span class="font-mono text-white/80">{{ selected }}</span> akan dirotasi
                        sekarang.
                    </span>
                    <span v-else>
                        File <span class="font-mono text-white/80">/etc/logrotate.d/{{ selected }}</span> akan dihapus.
                        Rotasi untuk log terkait tidak lagi berjalan otomatis.
                    </span>
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmAction = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg px-4 py-2 text-xs font-semibold text-white shadow-lg transition"
                        :class="
                            confirmAction === 'delete'
                                ? 'bg-rose-500 shadow-rose-500/25 hover:brightness-110'
                                : 'bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 shadow-indigo-500/25 hover:brightness-110'
                        "
                        @click="confirmAction === 'save' ? save() : confirmAction === 'rotate' ? rotate() : remove()"
                    >
                        {{
                            confirmAction === 'save'
                                ? 'Simpan'
                                : confirmAction === 'rotate'
                                  ? 'Rotate sekarang'
                                  : 'Hapus'
                        }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
