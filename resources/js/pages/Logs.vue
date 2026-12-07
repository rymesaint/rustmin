<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface LogFile {
    key: string;
    label: string;
}

interface Filters {
    unit: string | null;
    priority: string | null;
    file: string | null;
    lines: number;
}

interface Props {
    user: string;
    hostname: string;
    entries: string[];
    filters: Filters;
    file: string | null;
    files: LogFile[];
    priorities: string[];
    units: string[];
}

const props = defineProps<Props>();

const mode = ref<'file' | 'journal'>(props.file ? 'file' : 'journal');

const unitOptions = computed(() => [
    { value: '', label: 'semua unit' },
    ...props.units.map((name) => ({ value: name, label: name })),
]);

const fileOptions = computed(() => props.files.map((file) => ({ value: file.key, label: file.label })));
const unit = ref(props.filters.unit ?? '');
const priority = ref(props.filters.priority ?? '');
const fileKey = ref(props.file ?? 'syslog');
const lines = ref(props.filters.lines ?? 200);

watch(
    () => props.filters,
    (filters) => {
        unit.value = filters.unit ?? '';
        priority.value = filters.priority ?? '';
        lines.value = filters.lines ?? 200;
        if (filters.file) {
            mode.value = 'file';
            fileKey.value = filters.file;
        }
    },
);

const displayEntries = ref<string[]>([...props.entries]);
const logPre = ref<HTMLPreElement | null>(null);
const live = ref(false);
const liveStatus = ref<'idle' | 'connecting' | 'live' | 'error'>('idle');
let source: EventSource | null = null;

watch(
    () => props.entries,
    (entries) => {
        if (!live.value) {
            displayEntries.value = [...entries];
        }
    },
);

function scrollToBottom() {
    nextTick(() => {
        if (logPre.value) {
            logPre.value.scrollTop = logPre.value.scrollHeight;
        }
    });
}

function stopLive() {
    if (source) {
        source.close();
        source = null;
    }
    live.value = false;
    liveStatus.value = 'idle';
}

function toggleLive() {
    if (live.value) {
        stopLive();
        return;
    }

    const params = new URLSearchParams();
    if (mode.value === 'file') {
        params.set('file', fileKey.value);
    } else {
        if (unit.value) params.set('unit', unit.value);
        if (priority.value) params.set('priority', priority.value);
    }

    live.value = true;
    liveStatus.value = 'connecting';
    displayEntries.value = [];

    source = new EventSource(`/logs/stream?${params.toString()}`);

    source.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;

        if (data === '</stream>') {
            stopLive();
            return;
        }

        liveStatus.value = 'live';
        displayEntries.value.push(data);

        if (displayEntries.value.length > 1000) {
            displayEntries.value.splice(0, displayEntries.value.length - 1000);
        }

        scrollToBottom();
    });

    source.onopen = () => {
        liveStatus.value = 'live';
    };

    source.onerror = () => {
        liveStatus.value = source && source.readyState === EventSource.CLOSED ? 'idle' : 'error';
        if (source && source.readyState === EventSource.CLOSED) {
            live.value = false;
        }
    };
}

onUnmounted(stopLive);

watch(mode, () => {
    if (live.value) {
        stopLive();
    }
});

function load() {
    stopLive();
    if (mode.value === 'file') {
        router.get('/logs', { file: fileKey.value }, { preserveState: true, preserveScroll: true });
    } else {
        router.get(
            '/logs',
            { unit: unit.value || undefined, priority: priority.value || undefined, lines: lines.value },
            { preserveState: true, preserveScroll: true },
        );
    }
}
</script>

<template>
    <Head title="System Log" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="System Log" subtitle="Log">
        <GlassCard title="Filter">
            <div class="flex flex-wrap items-end gap-3">
                <div class="flex rounded-lg border border-white/10 bg-white/5 p-0.5 text-xs">
                    <button
                        type="button"
                        class="rounded-md px-3 py-1.5 transition"
                        :class="mode === 'journal' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'"
                        @click="mode = 'journal'"
                    >
                        Journal
                    </button>
                    <button
                        type="button"
                        class="rounded-md px-3 py-1.5 transition"
                        :class="mode === 'file' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'"
                        @click="mode = 'file'"
                    >
                        File log
                    </button>
                </div>

                <template v-if="mode === 'journal'">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Unit</span>
                        <SearchableSelect v-model="unit" :options="unitOptions" class="w-52" />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Prioritas</span>
                        <select v-model="priority" class="glass-input w-36 font-mono text-xs [&>option]:text-black">
                            <option value="">semua</option>
                            <option v-for="level in priorities" :key="level" :value="level">{{ level }}</option>
                        </select>
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Baris</span>
                        <input
                            v-model.number="lines"
                            type="number"
                            min="1"
                            max="1000"
                            class="glass-input w-24 font-mono text-xs"
                        />
                    </label>
                </template>

                <label v-else class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">File</span>
                    <SearchableSelect v-model="fileKey" :options="fileOptions" class="w-64" />
                </label>

                <button
                    type="button"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    @click="load"
                >
                    Tampilkan
                </button>
                <span class="text-xs text-white/30">{{ displayEntries.length }} baris</span>
                <button
                    type="button"
                    class="inline-flex items-center gap-2 rounded-xl px-4 py-2.5 text-xs font-semibold transition"
                    :class="
                        live
                            ? 'border border-rose-400/30 bg-rose-400/15 text-rose-200 hover:bg-rose-400/25'
                            : 'border border-emerald-400/30 bg-emerald-400/10 text-emerald-200 hover:bg-emerald-400/20'
                    "
                    @click="toggleLive"
                >
                    <span class="relative flex h-2 w-2" :class="live ? 'text-rose-400' : 'text-emerald-400'">
                        <span
                            v-if="live"
                            class="absolute inline-flex h-full w-full animate-ping rounded-full bg-rose-400 opacity-60"
                        />
                        <span
                            class="relative inline-flex h-2 w-2 rounded-full"
                            :class="live ? 'bg-rose-400' : 'bg-emerald-400'"
                        />
                    </span>
                    {{ live ? (liveStatus === 'connecting' ? 'Menghubungkan…' : 'Berhenti') : 'Live' }}
                </button>
            </div>
        </GlassCard>

        <GlassCard :title="file ? (files.find((f) => f.key === file)?.label ?? 'File log') : 'Journal'">
            <pre
                ref="logPre"
                class="max-h-[62vh] overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                >{{ displayEntries.join('\n') || 'Tidak ada entri log.' }}</pre>
        </GlassCard>
    </AppLayout>
</template>
