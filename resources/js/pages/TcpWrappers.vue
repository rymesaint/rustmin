<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Rule {
    index: number;
    file: string;
    daemon: string;
    clients: string;
    raw: string;
}

interface Props {
    user: string;
    hostname: string;
    rules: Rule[];
    allowContent: string;
    denyContent: string;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const newFile = ref('allow');
const newDaemon = ref('');
const newClients = ref('');
const confirmAdd = ref(false);

function submitAdd() {
    router.post(
        '/wrappers/add',
        { file: newFile.value, daemon: newDaemon.value.trim(), clients: newClients.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmAdd.value = false;
                newDaemon.value = '';
                newClients.value = '';
            },
        },
    );
}

const deleteTarget = ref<Rule | null>(null);

function submitDelete() {
    if (!deleteTarget.value) return;
    router.post(
        '/wrappers/delete',
        { file: deleteTarget.value.file, index: deleteTarget.value.index },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
            },
        },
    );
}

const allowText = ref(props.allowContent);
const denyText = ref(props.denyContent);
const rawTarget = ref<'allow' | 'deny' | null>(null);

watch(
    () => props.allowContent,
    (value) => {
        allowText.value = value;
    },
);

watch(
    () => props.denyContent,
    (value) => {
        denyText.value = value;
    },
);

function submitRaw() {
    if (!rawTarget.value) return;
    router.post(
        '/wrappers/save',
        { file: rawTarget.value, content: rawTarget.value === 'allow' ? allowText.value : denyText.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                rawTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="TCP Wrappers" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="TCP Wrappers" subtitle="Sistem">
        <GlassCard title="Aturan TCP Wrappers">
            <template #actions>
                <span class="text-xs text-white/30">{{ rules.length }} rule</span>
            </template>
            <p class="mb-4 text-xs leading-relaxed text-white/40">
                Aturan dari <span class="font-mono text-white/60">/etc/hosts.allow</span> dan
                <span class="font-mono text-white/60">/etc/hosts.deny</span> untuk daemon yang terhubung ke libwrap.
                Banyak daemon modern tidak lagi memakai libwrap &mdash; aturan ini hanya berpengaruh pada daemon yang
                mendukungnya.
            </p>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[680px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">File</th>
                            <th class="px-2 py-2 font-medium">Daemon</th>
                            <th class="px-2 py-2 font-medium">Klien</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="rule in rules"
                            :key="`${rule.file}-${rule.index}`"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="px-2 py-2.5">
                                <span
                                    class="rounded-full px-2 py-0.5 text-[10px]"
                                    :class="
                                        rule.file === 'allow'
                                            ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                            : 'border border-rose-400/25 bg-rose-400/10 text-rose-300'
                                    "
                                >
                                    hosts.{{ rule.file }}
                                </span>
                            </td>
                            <td class="px-2 py-2.5 text-white/80">{{ rule.daemon }}</td>
                            <td class="max-w-md truncate px-2 py-2.5 text-white/60" :title="rule.clients">
                                {{ rule.clients }}
                            </td>
                            <td class="px-2 py-2.5 text-right">
                                <button
                                    type="button"
                                    class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                    @click="deleteTarget = rule"
                                >
                                    Hapus
                                </button>
                            </td>
                        </tr>
                        <tr v-if="rules.length === 0">
                            <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                Tidak ada rule aktif di kedua file.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <form
                class="mt-5 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                @submit.prevent="confirmAdd = true"
            >
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">File</span>
                    <select v-model="newFile" class="glass-input w-36 font-mono text-xs">
                        <option value="allow">hosts.allow</option>
                        <option value="deny">hosts.deny</option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Daemon</span>
                    <input
                        v-model="newDaemon"
                        type="text"
                        placeholder="ALL atau sshd"
                        spellcheck="false"
                        class="glass-input w-40 font-mono text-xs"
                    />
                </label>
                <label class="block min-w-52 flex-1">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Klien</span>
                    <input
                        v-model="newClients"
                        type="text"
                        placeholder="192.0.2.0/255.255.255.0 atau .example.co.id"
                        spellcheck="false"
                        class="glass-input font-mono text-xs"
                    />
                </label>
                <button
                    type="submit"
                    :disabled="!newDaemon.trim() || !newClients.trim()"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Tambah rule…
                </button>
            </form>
            <p v-if="errors.daemon" class="mt-2 text-xs text-rose-300">{{ errors.daemon }}</p>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Edit hosts.allow">
                <textarea v-model="allowText" rows="12" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex justify-end">
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="rawTarget = 'allow'"
                    >
                        Simpan hosts.allow…
                    </button>
                </div>
            </GlassCard>

            <GlassCard title="Edit hosts.deny">
                <textarea v-model="denyText" rows="12" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex justify-end">
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="rawTarget = 'deny'"
                    >
                        Simpan hosts.deny…
                    </button>
                </div>
            </GlassCard>
        </div>
        <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>

        <div
            v-if="confirmAdd"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAdd = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Tambah rule?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">
                    {{ newDaemon.trim() }}: {{ newClients.trim() }}
                </p>
                <p class="mt-1 font-mono text-[11px] text-white/35">ke /etc/hosts.{{ newFile }}</p>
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
                        Tambah rule
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus rule?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">{{ deleteTarget.raw }}</p>
                <p class="mt-1 font-mono text-[11px] text-white/35">dari /etc/hosts.{{ deleteTarget.file }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDelete"
                    >
                        Hapus rule
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="rawTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="rawTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan hosts.{{ rawTarget }}?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Setiap baris harus berformat <span class="font-mono text-white/75">daemon: klien</span>. Cadangan
                    .bak.panel-* dibuat.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="rawTarget = null"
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
    </AppLayout>
</template>
