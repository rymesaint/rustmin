<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Report {
    domain: string;
    size: number;
    modified: number;
}

interface Props {
    user: string;
    hostname: string;
    domains: string[];
    reports: Report[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const generating = ref<string | null>(null);

function formatSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    return `${(bytes / 1024).toFixed(1)} KB`;
}

function formatDate(unixSeconds: number): string {
    return unixSeconds > 0 ? new Date(unixSeconds * 1000).toLocaleString('id-ID') : '—';
}

function reportFor(domain: string): Report | undefined {
    return props.reports.find((report) => report.domain === domain);
}

const showLog = ref(false);
const logLines = ref<string[]>([]);
const logPre = ref<HTMLPreElement | null>(null);
let logSource: EventSource | null = null;

function closeLogSource() {
    if (logSource) {
        logSource.close();
        logSource = null;
    }
}

function connectLog(domain: string) {
    closeLogSource();
    logLines.value = [];

    logSource = new EventSource(`/awstats/generate-log?domain=${encodeURIComponent(domain)}`);

    logSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;

        if (data === '</stream>') {
            closeLogSource();
            generating.value = null;
            setTimeout(() => router.reload(), 800);
            return;
        }

        logLines.value.push(data);

        if (logLines.value.length > 1000) {
            logLines.value.splice(0, logLines.value.length - 1000);
        }

        nextTick(() => {
            if (logPre.value) {
                logPre.value.scrollTop = logPre.value.scrollHeight;
            }
        });
    });
}

function closeLog() {
    closeLogSource();
    showLog.value = false;
    generating.value = null;
}

onUnmounted(closeLogSource);

async function generate(domain: string) {
    if (!window.confirm(`Buat/perbarui laporan AWStats untuk ${domain}? Proses ini membaca log server.`)) {
        return;
    }

    generating.value = domain;

    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const body = new URLSearchParams({ domain });
        const response = await fetch('/awstats/generate-live', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body,
        });
        const data = (await response.json()) as { started: boolean; message: string };

        if (!data.started) {
            window.alert(data.message);
            generating.value = null;
            return;
        }

        showLog.value = true;
        connectLog(domain);
    } catch {
        window.alert('Pembuatan laporan tidak dapat dimulai.');
        generating.value = null;
    }
}
</script>

<template>
    <Head title="AWStats Reporting" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="AWStats Reporting" subtitle="Statistik">
        <GlassCard title="Domain dengan AWStats">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Domain</th>
                            <th class="px-2 py-2 font-medium">Laporan terakhir</th>
                            <th class="px-2 py-2 font-medium">Ukuran</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5">
                        <tr v-for="domain in domains" :key="domain" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 font-mono text-white/80">{{ domain }}</td>
                            <td class="px-2 py-2.5 text-white/50">
                                {{ reportFor(domain) ? formatDate(reportFor(domain)!.modified) : 'belum dibuat' }}
                            </td>
                            <td class="px-2 py-2.5 font-mono text-white/40">
                                {{ reportFor(domain) ? formatSize(reportFor(domain)!.size) : '—' }}
                            </td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <a
                                        v-if="reportFor(domain)"
                                        :href="`/awstats/report/${domain}`"
                                        target="_blank"
                                        rel="noreferrer"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                    >
                                        Lihat laporan
                                    </a>
                                    <button
                                        type="button"
                                        :disabled="generating === domain"
                                        class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:opacity-50"
                                        @click="generate(domain)"
                                    >
                                        {{
                                            generating === domain
                                                ? 'Membuat…'
                                                : reportFor(domain)
                                                  ? 'Perbarui'
                                                  : 'Buat laporan'
                                        }}
                                    </button>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="domains.length === 0">
                            <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                Tidak ada konfigurasi AWStats yang ditemukan.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <div
            v-if="showLog"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="closeLog"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">Progres laporan AWStats</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="closeLog"
                    >
                        Tutup
                    </button>
                </div>
                <p class="mt-1 text-xs text-white/40">Output generator langsung…</p>
                <pre
                    ref="logPre"
                    class="glass-scroll mt-3 min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                    >{{ logLines.join('\n') || 'Menunggu output…' }}</pre>
            </section>
        </div>
    </AppLayout>
</template>
