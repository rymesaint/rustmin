<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Gem {
    name: string;
    version: string;
    default: boolean;
}

interface Props {
    user: string;
    hostname: string;
    gems: Gem[];
    version: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const search = ref('');
const showDefaultOnly = ref(false);

const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();
    return props.gems.filter((gem) => {
        if (showDefaultOnly.value && !gem.default) return false;
        return !query || gem.name.toLowerCase().includes(query);
    });
});

const installForm = useForm({ name: '', version: '' });
const uninstallTarget = ref<Gem | null>(null);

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
    logSource = new EventSource(`/ruby/op-log?op=${op}`);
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
    installForm.post('/ruby/install', {
        preserveScroll: true,
        onSuccess: () => {
            connectLog('install', `Install ${installForm.name}`);
            installForm.reset();
        },
    });
}

function submitUninstall() {
    if (!uninstallTarget.value) return;
    const target = uninstallTarget.value;
    router.post(
        '/ruby/uninstall',
        { name: target.name, version: target.version },
        {
            preserveScroll: true,
            onSuccess: () => {
                uninstallTarget.value = null;
                connectLog('uninstall', `Uninstall ${target.name} ${target.version}`);
            },
        },
    );
}
</script>

<template>
    <Head title="Ruby Gems" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Ruby Gems" subtitle="Sistem">
        <GlassCard title="Ruby Gems Terpasang">
            <template #actions>
                <span class="text-xs text-white/30">gem {{ props.version }} · {{ filtered.length }} gem</span>
            </template>

            <form class="mb-4 flex flex-wrap items-end gap-2" @submit.prevent="submitInstall">
                <label class="block min-w-48 flex-1 sm:max-w-xs">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama gem</span>
                    <input
                        v-model="installForm.name"
                        type="text"
                        placeholder="Mis. rails"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <label class="block w-36">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Versi (opsional)</span>
                    <input
                        v-model="installForm.version"
                        type="text"
                        placeholder="7.1.0"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <button
                    type="submit"
                    :disabled="installForm.processing || !installForm.name.trim()"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Install
                </button>
                <p v-if="errors.name || errors.version" class="w-full text-xs text-rose-300">
                    {{ errors.name || errors.version }}
                </p>
            </form>

            <div class="mb-4 flex flex-wrap items-center gap-3">
                <input v-model="search" type="search" placeholder="Cari gem…" class="glass-input w-full sm:w-72" />
                <label class="flex cursor-pointer items-center gap-2 text-xs text-white/60">
                    <input v-model="showDefaultOnly" type="checkbox" class="glass-check" />
                    Hanya gem bawaan (default)
                </label>
            </div>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[560px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Gem</th>
                            <th class="px-2 py-2 font-medium">Versi</th>
                            <th class="px-2 py-2 font-medium">Jenis</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="gem in filtered"
                            :key="`${gem.name}-${gem.version}`"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="px-2 py-2.5 text-white/80">{{ gem.name }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ gem.version }}</td>
                            <td class="px-2 py-2.5">
                                <span
                                    class="rounded-full px-2 py-0.5 text-[10px]"
                                    :class="
                                        gem.default
                                            ? 'border border-white/15 bg-white/5 text-white/50'
                                            : 'border border-indigo-400/25 bg-indigo-400/10 text-indigo-200'
                                    "
                                >
                                    {{ gem.default ? 'default' : 'terpasang' }}
                                </span>
                            </td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="uninstallTarget = gem"
                                >
                                    Uninstall
                                </button>
                            </td>
                        </tr>
                        <tr v-if="filtered.length === 0">
                            <td colspan="4" class="px-2 py-6 text-center text-white/30">Tidak ada gem yang cocok.</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <p class="mt-4 text-xs leading-relaxed text-white/35">
                Daftar dari `gem list`. Instalasi dan pencabutan berjalan di background dengan log langsung. Instalasi
                memakai gem versi terbaru kecuali versi diisi.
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
                <h2 class="text-lg font-semibold">Uninstall gem?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">
                    {{ uninstallTarget.name }} <span class="text-white/40">{{ uninstallTarget.version }}</span>
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">Versi gem ini akan dihapus dari sistem.</p>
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
