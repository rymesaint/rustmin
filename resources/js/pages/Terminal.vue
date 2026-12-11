<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { nextTick, onMounted, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Props {
    user: string;
    hostname: string;
    cwd: string;
}

const props = defineProps<Props>();

interface TermLine {
    id: number;
    text: string;
    kind: 'command' | 'output' | 'error';
}

const lines = ref<TermLine[]>([]);
const command = ref('');
const cwd = ref(props.cwd);
const previousCwd = ref('');
const busy = ref(false);
const history = ref<string[]>([]);
const historyIndex = ref(-1);
const scrollArea = ref<HTMLDivElement | null>(null);
const inputEl = ref<HTMLInputElement | null>(null);

let lineSeq = 0;

function push(kind: TermLine['kind'], text: string) {
    for (const part of text.split('\n')) {
        lines.value.push({ id: ++lineSeq, text: part, kind });
    }
    if (lines.value.length > 2000) {
        lines.value.splice(0, lines.value.length - 2000);
    }
    nextTick(() => {
        if (scrollArea.value) {
            scrollArea.value.scrollTop = scrollArea.value.scrollHeight;
        }
    });
}

function prompt(): string {
    return `${props.user || 'root'}@${props.hostname}:${cwd.value}#`;
}

function normalizePath(path: string): string {
    const parts: string[] = [];
    for (const part of path.split('/')) {
        if (!part || part === '.') continue;
        if (part === '..') {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    return `/${parts.join('/')}`;
}

function resolveCd(arg: string): string {
    const target = arg.trim();
    if (!target || target === '~') return normalizePath(props.cwd);
    if (target === '-') return previousCwd.value || cwd.value;
    if (target.startsWith('~/')) return normalizePath(`${props.cwd}/${target.slice(2)}`);
    if (target.startsWith('/')) return normalizePath(target);
    return normalizePath(`${cwd.value}/${target}`);
}

function handleClientCommand(raw: string): boolean {
    const trimmed = raw.trim();
    if (trimmed === 'clear') {
        lines.value = [];
        return true;
    }
    const cdMatch = /^cd(?:\s+(.+))?$/.exec(trimmed);
    if (cdMatch) {
        const next = resolveCd(cdMatch[1] ?? '');
        if (next !== cwd.value) {
            previousCwd.value = cwd.value;
            cwd.value = next;
        }
        return true;
    }
    return false;
}

async function submit() {
    const raw = command.value;
    if (!raw.trim() || busy.value) return;

    push('command', `${prompt()} ${raw}`);
    history.value.unshift(raw);
    historyIndex.value = -1;
    command.value = '';

    if (handleClientCommand(raw)) {
        inputEl.value?.focus();
        return;
    }

    busy.value = true;
    try {
        const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
        const token = tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';

        const response = await fetch('/terminal/run', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': token,
                Accept: 'application/json',
            },
            body: new URLSearchParams({ command: raw, cwd: cwd.value }),
        });
        const data = (await response.json()) as {
            ok: boolean;
            output: string;
            exit_code: number;
            truncated: boolean;
            message: string;
        };

        if (!data.ok) {
            push('error', data.message || 'Perintah gagal dijalankan.');
        } else {
            if (data.output) {
                push(data.exit_code === 0 ? 'output' : 'error', data.output);
            }
            if (data.truncated) {
                push('error', '…output dipotong (hanya 100.000 karakter terakhir yang ditampilkan).');
            }
            if (data.exit_code !== 0) {
                push('error', `[exit ${data.exit_code}]`);
            }
        }
    } catch {
        push('error', 'Koneksi ke terminal terputus.');
    } finally {
        busy.value = false;
        inputEl.value?.focus();
    }
}

function onKeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowUp') {
        event.preventDefault();
        if (historyIndex.value < history.value.length - 1) {
            historyIndex.value += 1;
            command.value = history.value[historyIndex.value] ?? '';
        }
    } else if (event.key === 'ArrowDown') {
        event.preventDefault();
        if (historyIndex.value > 0) {
            historyIndex.value -= 1;
            command.value = history.value[historyIndex.value] ?? '';
        } else {
            historyIndex.value = -1;
            command.value = '';
        }
    }
}

onMounted(() => {
    push('output', `Terminal server — perintah dijalankan sebagai root di ${props.hostname}.`);
    push('output', 'Semua perintah tercatat di audit log. Program interaktif (vim, top, htop) tidak didukung;');
    push('output', 'gunakan perintah sekali-jalan. Ketik clear untuk membersihkan layar, cd untuk pindah direktori.');
    inputEl.value?.focus();
});
</script>

<template>
    <Head title="Terminal" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Terminal" subtitle="Sistem">
        <GlassCard title="Terminal">
            <template #actions>
                <span
                    class="rounded-full border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] text-amber-200"
                >
                    root · terekam di audit log
                </span>
            </template>

            <div
                ref="scrollArea"
                class="glass-editor h-[26rem] overflow-y-auto whitespace-pre-wrap font-mono text-xs leading-relaxed"
                @click="inputEl?.focus()"
            >
                <p
                    v-for="line in lines"
                    :key="line.id"
                    :class="
                        line.kind === 'command'
                            ? 'text-emerald-300'
                            : line.kind === 'error'
                              ? 'text-rose-300'
                              : 'text-white/70'
                    "
                >
                    {{ line.text || ' ' }}
                </p>
                <p v-if="busy" class="text-white/40">…menjalankan…</p>
            </div>

            <form class="mt-3 flex items-center gap-2" @submit.prevent="submit">
                <span class="shrink-0 font-mono text-xs text-emerald-300">{{ prompt() }}</span>
                <input
                    ref="inputEl"
                    v-model="command"
                    type="text"
                    spellcheck="false"
                    autocomplete="off"
                    :disabled="busy"
                    placeholder="Ketik perintah, mis. df -h"
                    class="glass-input font-mono text-xs"
                    @keydown="onKeydown"
                />
                <button
                    type="submit"
                    :disabled="busy || !command.trim()"
                    class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Jalankan
                </button>
            </form>

            <p class="mt-3 text-xs leading-relaxed text-white/40">
                Batas waktu 25 detik per perintah dan output maks 100.000 karakter terakhir. Panah atas/bawah untuk
                riwayat perintah sesi ini. Direktori kerja tersimpan selama halaman terbuka.
            </p>
        </GlassCard>
    </AppLayout>
</template>
