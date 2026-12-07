<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Printer {
    name: string;
    state: string;
    enabled: boolean;
    uri: string;
}

interface PrintJob {
    rank: string;
    owner: string;
    id: string;
    title: string;
}

interface PrinterJobs {
    printer: string;
    jobs: PrintJob[];
}

interface Props {
    user: string;
    hostname: string;
    installed: boolean;
    printers: Printer[];
    serviceStatus: string;
    statusText: string;
    jobs: PrinterJobs[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const defaultPrinter = computed(() => {
    const line = props.statusText.split('\n').find((l) => l.includes('system default destination:'));
    return line?.split(':').slice(1).join(':').trim() ?? '';
});

// Setup CUPS

const confirmSetup = ref(false);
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

function connectLog() {
    closeLogSource();
    logLines.value = [];
    showLog.value = true;
    logSource = new EventSource('/printers/setup-log');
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

function submitSetup() {
    router.post(
        '/printers/setup',
        {},
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmSetup.value = false;
                connectLog();
            },
        },
    );
}

// Layanan CUPS

const serviceTarget = ref<string | null>(null);

function submitService() {
    if (!serviceTarget.value) return;
    router.post(
        '/printers/service',
        { action: serviceTarget.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                serviceTarget.value = null;
            },
        },
    );
}

// Printer

const printerTarget = ref<{ printer: Printer; action: string } | null>(null);

function submitPrinterAction() {
    if (!printerTarget.value) return;
    router.post(
        '/printers/action',
        { name: printerTarget.value.printer.name, action: printerTarget.value.action },
        {
            preserveScroll: true,
            onSuccess: () => {
                printerTarget.value = null;
            },
        },
    );
}

const newName = ref('');
const newUri = ref('');
const newModel = ref('');
const confirmAdd = ref(false);

function submitAdd() {
    router.post(
        '/printers/add',
        { name: newName.value.trim(), uri: newUri.value.trim(), model: newModel.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmAdd.value = false;
                newName.value = '';
                newUri.value = '';
                newModel.value = '';
            },
        },
    );
}

// Jobs

const cancelTarget = ref<PrintJob | null>(null);

function submitCancel() {
    if (!cancelTarget.value) return;
    router.post(
        '/printers/cancel',
        { job: cancelTarget.value.id },
        {
            preserveScroll: true,
            onSuccess: () => {
                cancelTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Printer Administration" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Printer Administration" subtitle="Sistem">
        <GlassCard v-if="!installed" title="CUPS Belum Terpasang">
            <p class="text-xs leading-relaxed text-white/50">
                CUPS (sistem pencetakan) belum terpasang di server ini. Pasang sekarang untuk mengelola printer,
                antrean, dan pekerjaan cetak.
            </p>
            <button
                type="button"
                class="mt-4 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                @click="confirmSetup = true"
            >
                Setup / Install CUPS…
            </button>
        </GlassCard>

        <template v-else>
            <GlassCard title="Status CUPS">
                <template #actions>
                    <div class="flex gap-1.5">
                        <button
                            type="button"
                            class="rounded-lg border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1.5 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                            @click="serviceTarget = 'start'"
                        >
                            Start
                        </button>
                        <button
                            type="button"
                            class="rounded-lg border border-amber-400/25 bg-amber-400/10 px-2.5 py-1.5 text-[11px] font-medium text-amber-200 transition hover:bg-amber-400/20"
                            @click="serviceTarget = 'restart'"
                        >
                            Restart
                        </button>
                        <button
                            type="button"
                            class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-2.5 py-1.5 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="serviceTarget = 'stop'"
                        >
                            Stop
                        </button>
                    </div>
                </template>
                <p class="text-sm text-white/70">
                    Layanan cups:
                    <span
                        class="font-mono"
                        :class="serviceStatus === 'active' ? 'text-emerald-300' : 'text-white/45'"
                        >{{ serviceStatus || '—' }}</span
                    >
                    <span v-if="defaultPrinter">
                        · Default: <span class="font-mono text-white/85">{{ defaultPrinter }}</span></span
                    >
                </p>
                <pre
                    v-if="statusText"
                    class="glass-editor mt-3 max-h-48 overflow-y-auto whitespace-pre-wrap text-[11px]"
                    >{{ statusText }}</pre>
            </GlassCard>

            <GlassCard title="Printer">
                <template #actions>
                    <span class="text-xs text-white/30">{{ printers.length }} printer</span>
                </template>
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[760px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Nama</th>
                                <th class="px-2 py-2 font-medium">Status</th>
                                <th class="px-2 py-2 font-medium">URI</th>
                                <th class="px-2 py-2 text-right font-medium">Aksi</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="printer in printers"
                                :key="printer.name"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td class="px-2 py-2.5 text-white/80">
                                    {{ printer.name }}
                                    <span
                                        v-if="printer.name === defaultPrinter"
                                        class="ml-1 rounded-full border border-indigo-400/25 bg-indigo-400/10 px-1.5 py-0.5 text-[9px] text-indigo-200"
                                        >default</span
                                    >
                                </td>
                                <td class="max-w-72 truncate px-2 py-2.5 text-white/55" :title="printer.state">
                                    {{ printer.state.replace(`printer ${printer.name} `, '') }}
                                </td>
                                <td class="max-w-56 truncate px-2 py-2.5 text-cyan-200/80" :title="printer.uri">
                                    {{ printer.uri || '—' }}
                                </td>
                                <td class="px-2 py-2.5">
                                    <div class="flex flex-wrap justify-end gap-1">
                                        <button
                                            v-if="!printer.enabled"
                                            type="button"
                                            class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2 py-1 text-[11px] text-emerald-300 transition hover:bg-emerald-400/20"
                                            @click="printerTarget = { printer, action: 'enable' }"
                                        >
                                            Enable
                                        </button>
                                        <button
                                            v-else
                                            type="button"
                                            class="rounded-md border border-amber-400/25 bg-amber-400/10 px-2 py-1 text-[11px] text-amber-200 transition hover:bg-amber-400/20"
                                            @click="printerTarget = { printer, action: 'disable' }"
                                        >
                                            Disable
                                        </button>
                                        <button
                                            v-if="printer.name !== defaultPrinter"
                                            type="button"
                                            class="rounded-md border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-white/70 transition hover:border-white/20 hover:text-white"
                                            @click="printerTarget = { printer, action: 'default' }"
                                        >
                                            Jadikan default
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[11px] text-rose-300 transition hover:bg-rose-400/20"
                                            @click="printerTarget = { printer, action: 'delete' }"
                                        >
                                            Hapus…
                                        </button>
                                    </div>
                                </td>
                            </tr>
                            <tr v-if="printers.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Belum ada printer terdaftar.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>

                <form
                    class="mt-5 grid gap-3 border-t border-white/10 pt-4 sm:grid-cols-3"
                    @submit.prevent="confirmAdd = true"
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama printer</span>
                        <input
                            v-model="newName"
                            type="text"
                            placeholder="OfficePrinter"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Device URI</span>
                        <input
                            v-model="newUri"
                            type="text"
                            placeholder="ipp://192.0.2.10/ipp/print"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Model / PPD (opsional)</span
                        >
                        <input
                            v-model="newModel"
                            type="text"
                            placeholder="everywhere"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <div class="sm:col-span-3">
                        <button
                            type="submit"
                            :disabled="!newName.trim() || !newUri.trim()"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Tambah printer…
                        </button>
                        <p v-if="errors.name" class="mt-2 text-xs text-rose-300">{{ errors.name }}</p>
                    </div>
                </form>
                <p class="mt-3 text-xs leading-relaxed text-white/35">
                    Contoh URI: <span class="font-mono">ipp://printer.local/ipp/print</span>,
                    <span class="font-mono">socket://192.0.2.10:9100</span>, <span class="font-mono">usb://…</span>.
                    Model kosong memakai IPP Everywhere (<span class="font-mono">everywhere</span>).
                </p>
            </GlassCard>

            <GlassCard v-for="entry in jobs" :key="entry.printer" :title="`Antrean: ${entry.printer}`">
                <div class="space-y-1.5 font-mono text-xs">
                    <div
                        v-for="job in entry.jobs"
                        :key="job.id"
                        class="flex items-center justify-between gap-3 rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2"
                    >
                        <span class="min-w-0 truncate text-white/70">
                            <span class="text-white/40">{{ job.rank }}</span> · {{ job.id }} · {{ job.owner }}
                            <span class="text-white/45">{{ job.title }}</span>
                        </span>
                        <button
                            type="button"
                            class="shrink-0 rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[10px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="cancelTarget = job"
                        >
                            Batalkan
                        </button>
                    </div>
                    <p v-if="entry.jobs.length === 0" class="py-3 text-center text-white/30">
                        Tidak ada pekerjaan dalam antrean.
                    </p>
                </div>
            </GlassCard>
        </template>

        <GlassCard v-if="showLog" title="Log: Instalasi CUPS">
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
            v-if="confirmSetup"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetup = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Install CUPS?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Paket <span class="font-mono text-white/80">cups</span> dipasang via apt di background dengan log
                    langsung.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSetup = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitSetup"
                    >
                        Install CUPS
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="serviceTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="serviceTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ serviceTarget }} layanan CUPS?</h2>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="serviceTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitService"
                    >
                        Jalankan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="printerTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="printerTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">
                    {{ printerTarget.action === 'delete' ? 'Hapus printer?' : `${printerTarget.action} printer?` }}
                </h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ printerTarget.printer.name }}</p>
                <p v-if="printerTarget.action === 'delete'" class="mt-2 text-sm text-amber-200/80">
                    Printer dihapus dari CUPS dan antreannya dibatalkan.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="printerTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg px-4 py-2 text-xs font-semibold text-white shadow-lg transition hover:brightness-110"
                        :class="
                            printerTarget.action === 'delete'
                                ? 'bg-rose-500 shadow-rose-500/25'
                                : 'bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 shadow-indigo-500/25'
                        "
                        @click="submitPrinterAction"
                    >
                        Jalankan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmAdd"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAdd = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Tambah printer?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">
                    {{ newName.trim() }} → {{ newUri.trim()
                    }}<span v-if="newModel.trim()"> · {{ newModel.trim() }}</span>
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmAdd = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitAdd"
                    >
                        Tambah printer
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="cancelTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="cancelTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Batalkan pekerjaan cetak?</h2>
                <p class="mt-2 font-mono text-sm text-white/80">{{ cancelTarget.id }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="cancelTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitCancel"
                    >
                        Batalkan pekerjaan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
