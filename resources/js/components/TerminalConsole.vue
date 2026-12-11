<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue';

interface Props {
    username: string;
    hostname: string;
    initialCwd: string;
    endpoint: string;
    completeEndpoint?: string;
    extraParams?: Record<string, string>;
    introLines?: string[];
}

const props = defineProps<Props>();

interface TermLine {
    id: number;
    text: string;
    kind: 'command' | 'output' | 'error';
}

const lines = ref<TermLine[]>([]);
const command = ref('');
const cwd = ref(props.initialCwd);
const previousCwd = ref('');
const busy = ref(false);
const history = ref<string[]>([]);
const historyIndex = ref(-1);
const scrollArea = ref<HTMLDivElement | null>(null);
const inputEl = ref<HTMLInputElement | null>(null);

let lineSeq = 0;
let lastCompletion: { word: string; candidates: string[] } | null = null;

function csrfToken(): string {
    const tokenEntry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
    return tokenEntry ? decodeURIComponent(tokenEntry.slice('XSRF-TOKEN='.length)) : '';
}

function onInput() {
    lastCompletion = null;
}

function commonPrefix(values: string[]): string {
    let prefix = values[0] ?? '';
    for (const value of values.slice(1)) {
        while (prefix && !value.startsWith(prefix)) {
            prefix = prefix.slice(0, -1);
        }
        if (!prefix) break;
    }
    return prefix;
}

async function completeWord() {
    if (busy.value || !props.completeEndpoint) return;
    const input = inputEl.value;
    if (!input) return;

    const valueAtStart = input.value;
    const cursor = input.selectionStart ?? input.value.length;
    const before = input.value.slice(0, cursor);
    const match = /(?:^|\s)(\S*)$/.exec(before);
    if (!match) return;

    const word = match[1];
    const wordStart = cursor - word.length;
    const isCommand = before.slice(0, wordStart).trim() === '';
    const base = word.slice(word.lastIndexOf('/') + 1);

    let candidates: string[] = [];
    try {
        const response = await fetch(props.completeEndpoint, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': csrfToken(),
                Accept: 'application/json',
            },
            body: new URLSearchParams({
                cwd: cwd.value,
                word,
                command_position: isCommand ? '1' : '0',
                ...props.extraParams,
            }),
        });
        const data = (await response.json()) as { candidates?: string[] };
        candidates = data.candidates ?? [];
    } catch {
        return;
    }

    if (input.value !== valueAtStart || !candidates.length) {
        lastCompletion = null;
        return;
    }

    const replaceFrom = wordStart + (word.length - base.length);
    const escapeSpaces = (text: string) => text.replace(/ /g, '\\ ');
    let inserted: string;

    if (candidates.length === 1) {
        const only = candidates[0];
        inserted = escapeSpaces(only.slice(base.length)) + (only.endsWith('/') ? '' : ' ');
    } else {
        const names = candidates.map((candidate) => (candidate.endsWith('/') ? candidate.slice(0, -1) : candidate));
        const prefix = commonPrefix(names);
        if (prefix.length <= base.length) {
            if (
                lastCompletion &&
                lastCompletion.word === word &&
                lastCompletion.candidates.join('\0') === candidates.join('\0')
            ) {
                push('output', candidates.join('  '));
            }
            lastCompletion = { word, candidates };
            return;
        }
        inserted = escapeSpaces(prefix.slice(base.length));
    }

    lastCompletion = null;
    const newValue = input.value.slice(0, replaceFrom) + inserted + input.value.slice(cursor);
    input.value = newValue;
    command.value = newValue;
    const pos = replaceFrom + inserted.length;
    input.focus();
    input.setSelectionRange(pos, pos);
}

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
    const user = props.username || 'root';
    const suffix = user === 'root' ? '#' : '$';
    return `${user}@${props.hostname}:${cwd.value}${suffix}`;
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
    if (!target || target === '~') return normalizePath(props.initialCwd);
    if (target === '-') return previousCwd.value || cwd.value;
    if (target.startsWith('~/')) return normalizePath(`${props.initialCwd}/${target.slice(2)}`);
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

    lastCompletion = null;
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
        const response = await fetch(props.endpoint, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': csrfToken(),
                Accept: 'application/json',
            },
            body: new URLSearchParams({ command: raw, cwd: cwd.value, ...props.extraParams }),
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
    if (event.key === 'Tab') {
        event.preventDefault();
        void completeWord();
    } else if (event.key === 'ArrowUp') {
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
    for (const line of props.introLines ?? []) {
        push('output', line);
    }
    inputEl.value?.focus();
});
</script>

<template>
    <div
        ref="scrollArea"
        class="glass-editor h-[26rem] overflow-y-auto whitespace-pre-wrap font-mono text-xs leading-relaxed"
        @click="inputEl?.focus()"
    >
        <p
            v-for="line in lines"
            :key="line.id"
            :class="
                line.kind === 'command' ? 'text-emerald-300' : line.kind === 'error' ? 'text-rose-300' : 'text-white/70'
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
            placeholder="Ketik perintah, mis. df -h"
            :disabled="busy"
            class="glass-input font-mono text-xs"
            @input="onInput"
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
        Batas waktu 25 detik per perintah dan output maks 100.000 karakter terakhir. Tab melengkapi nama perintah, file,
        dan direktori. Panah atas/bawah untuk riwayat perintah sesi ini. Direktori kerja tersimpan selama halaman
        terbuka.
    </p>
</template>
