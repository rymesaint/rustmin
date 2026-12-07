<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface PerlModule {
    name: string;
    version: string;
}

interface Props {
    user: string;
    hostname: string;
    modules: PerlModule[];
    version: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const search = ref('');
const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();
    if (!query) return props.modules;
    return props.modules.filter((m) => m.name.toLowerCase().includes(query));
});

const PAGE_SIZE = 50;
const currentPage = ref(1);
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / PAGE_SIZE)));
const paged = computed(() => filtered.value.slice((currentPage.value - 1) * PAGE_SIZE, currentPage.value * PAGE_SIZE));

watch(search, () => {
    currentPage.value = 1;
});

watch(totalPages, (pages) => {
    if (currentPage.value > pages) {
        currentPage.value = pages;
    }
});

const installForm = useForm({ module: '' });
const uninstallTarget = ref<PerlModule | null>(null);

const showLog = ref(false);
const logTitle = ref('');
const logLines = ref<string[]>([]);
const logPre = ref<HTMLPreElement | null>(null);
let logSource: EventSource | null = null;

function closeLogSource() {
    if (logSource) {
        logSource.close();
        logSource = null;
    }
}

function connectLog(op: 'install' | 'uninstall', title: string) {
    closeLogSource();
    logLines.value = [];
    logTitle.value = title;
    showLog.value = true;
    logSource = new EventSource(`/perl/op-log?op=${op}`);
    logSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;
        if (data === '</stream>') {
            closeLogSource();
            setTimeout(() => router.reload(), 800);
            return;
        }
        logLines.value.push(data);
        if (logLines.value.length > 1000) {
            logLines.value.splice(0, logLines.value.length - 1000);
        }
        nextTick(() => {
            if (logPre.value) logPre.value.scrollTop = logPre.value.scrollHeight;
        });
    });
}

function closeLog() {
    closeLogSource();
    showLog.value = false;
}

onUnmounted(closeLogSource);

function submitInstall() {
    installForm.post('/perl/install', {
        preserveScroll: true,
        onSuccess: () => {
            connectLog('install', `Install ${installForm.module}`);
            installForm.reset('module');
        },
    });
}

function submitUninstall() {
    if (!uninstallTarget.value) return;
    const name = uninstallTarget.value.name;
    router.post(
        '/perl/uninstall',
        { module: name },
        {
            preserveScroll: true,
            onSuccess: () => {
                uninstallTarget.value = null;
                connectLog('uninstall', `Uninstall ${name}`);
            },
        },
    );
}
</script>

<template>
    <Head title="Perl Modules" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Perl Modules" subtitle="Sistem">
        <GlassCard title="Modul Perl Terpasang">
            <template #actions>
                <span class="text-xs text-white/30">{{ props.version }} · {{ filtered.length }} modul</span>
            </template>

            <form class="mb-4 flex flex-wrap items-end gap-2" @submit.prevent="submitInstall">
                <label class="block min-w-56 flex-1 sm:max-w-sm">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Install modul CPAN</span
                    >
                    <input
                        v-model="installForm.module"
                        type="text"
                        placeholder="Mis. Mojolicious atau DBD::mysql"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <button
                    type="submit"
                    :disabled="installForm.processing || !installForm.module.trim()"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Install
                </button>
                <p v-if="errors.module" class="w-full text-xs text-rose-300">{{ errors.module }}</p>
            </form>

            <input v-model="search" type="search" placeholder="Cari modul…" class="glass-input mb-4 w-full sm:w-72" />

            <div class="overflow-x-auto">
                <table class="w-full min-w-[560px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Modul</th>
                            <th class="px-2 py-2 font-medium">Versi</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="mod in paged" :key="mod.name" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/80">{{ mod.name }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ mod.version || '—' }}</td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="uninstallTarget = mod"
                                >
                                    Uninstall
                                </button>
                            </td>
                        </tr>
                        <tr v-if="filtered.length === 0">
                            <td colspan="3" class="px-2 py-6 text-center text-white/30">Tidak ada modul yang cocok.</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
                <p class="text-xs text-white/40">
                    Halaman {{ currentPage }} dari {{ totalPages }} · menampilkan {{ paged.length }} dari
                    {{ filtered.length }} modul
                </p>
                <div class="flex gap-2">
                    <button
                        type="button"
                        :disabled="currentPage <= 1"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        @click="currentPage -= 1"
                    >
                        ← Sebelumnya
                    </button>
                    <button
                        type="button"
                        :disabled="currentPage >= totalPages"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        @click="currentPage += 1"
                    >
                        Berikutnya →
                    </button>
                </div>
            </div>

            <p class="mt-4 text-xs leading-relaxed text-white/35">
                Daftar dari `cpan -l`. Instalasi berjalan di background dengan log langsung. Uninstall hanya menghapus
                file modul yang terpasang via CPAN di /usr/local — modul bawaan paket sistem tidak disentuh.
            </p>
        </GlassCard>

        <GlassCard v-if="showLog" :title="`Log: ${logTitle}`">
            <template #actions>
                <button type="button" class="text-xs text-white/40 transition hover:text-white" @click="closeLog">
                    Tutup
                </button>
            </template>
            <pre
                ref="logPre"
                class="glass-editor max-h-96 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed"
                >{{ logLines.join('\n') || 'Menunggu output…' }}</pre>
        </GlassCard>

        <div
            v-if="uninstallTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="uninstallTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Uninstall modul?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">
                    {{ uninstallTarget.name }} <span class="text-white/40">{{ uninstallTarget.version }}</span>
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    File modul CPAN ini akan dihapus. Aplikasi yang memakainya bisa berhenti bekerja.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="uninstallTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitUninstall"
                    >
                        Uninstall
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
