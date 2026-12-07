<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Chain {
    name: string;
    policy: string;
    rules: string[];
}

interface Props {
    user: string;
    hostname: string;
    table: string;
    family: string;
    chains: Chain[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const TABLES = ['filter', 'mangle', 'nat', 'raw', 'security'];

function selectTable(table: string) {
    router.get('/firewall', { table, family: props.family }, { preserveState: true, preserveScroll: true });
}

function selectFamily(family: string) {
    router.get('/firewall', { table: props.table, family }, { preserveState: true, preserveScroll: true });
}

const binName = computed(() => (props.family === 'ipv6' ? 'ip6tables' : 'iptables'));

const formChain = ref('INPUT');
const formTarget = ref('ACCEPT');
const formProto = ref('tcp');
const formSource = ref('');
const formDport = ref('');
const confirmAdd = ref(false);

function submitAdd() {
    router.post(
        '/firewall/add',
        {
            table: props.table,
            family: props.family,
            chain: formChain.value,
            target: formTarget.value,
            proto: formProto.value,
            source: formSource.value.trim(),
            dport: formDport.value.trim(),
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmAdd.value = false;
                formSource.value = '';
                formDport.value = '';
            },
        },
    );
}

const deleteTarget = ref<{ chain: string; spec: string } | null>(null);

function submitDelete() {
    if (!deleteTarget.value) return;
    router.post(
        '/firewall/delete',
        { table: props.table, family: props.family, chain: deleteTarget.value.chain, spec: deleteTarget.value.spec },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
            },
        },
    );
}
</script>

<template>
    <Head title="Linux Firewall (iptables/ip6tables)" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Linux Firewall" subtitle="Sistem">
        <GlassCard title="Linux Firewall (iptables)">
            <template #actions>
                <span class="font-mono text-[11px] text-white/30">{{ binName }} -t {{ table }}</span>
            </template>
            <p class="text-xs leading-relaxed text-amber-200/80">
                Perhatian: firewalld aktif di server ini dan mengelola aturan nftable-nya sendiri. Rule iptables
                langsung di sini dapat tertimpa saat firewalld dimuat ulang. Gunakan halaman Firewalld untuk perubahan
                utama; halaman ini untuk melihat dan mengelola rule iptables manual (mis. rule fail2ban).
            </p>
            <div class="mt-4 flex flex-wrap items-center gap-1.5">
                <span class="mr-1 text-[11px] uppercase tracking-wider text-white/40">Keluarga IP</span>
                <button
                    type="button"
                    class="rounded-lg border px-3 py-2 font-mono text-xs transition"
                    :class="
                        family === 'ipv4'
                            ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                            : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                    "
                    @click="selectFamily('ipv4')"
                >
                    IPv4 (iptables)
                </button>
                <button
                    type="button"
                    class="rounded-lg border px-3 py-2 font-mono text-xs transition"
                    :class="
                        family === 'ipv6'
                            ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                            : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                    "
                    @click="selectFamily('ipv6')"
                >
                    IPv6 (ip6tables)
                </button>
            </div>
            <div class="mt-3 flex flex-wrap gap-1.5">
                <button
                    v-for="name in TABLES"
                    :key="name"
                    type="button"
                    class="rounded-lg border px-3 py-2 font-mono text-xs transition"
                    :class="
                        name === table
                            ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                            : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                    "
                    @click="selectTable(name)"
                >
                    {{ name }}
                </button>
            </div>
        </GlassCard>

        <GlassCard v-for="chain in chains" :key="chain.name" :title="`Chain ${chain.name}`">
            <template #actions>
                <span
                    class="rounded-full px-2.5 py-1 font-mono text-[11px]"
                    :class="
                        chain.policy === 'ACCEPT'
                            ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                            : chain.policy === 'DROP'
                              ? 'border border-rose-400/25 bg-rose-400/10 text-rose-300'
                              : 'border border-white/10 bg-white/5 text-white/45'
                    "
                >
                    {{ chain.policy || '—' }}
                </span>
            </template>
            <div class="space-y-1.5 font-mono text-[11px] leading-relaxed">
                <div
                    v-for="(rule, index) in chain.rules"
                    :key="index"
                    class="flex items-center justify-between gap-3 rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2 transition hover:bg-white/[0.04]"
                >
                    <span class="min-w-0 break-all text-white/70">{{ rule }}</span>
                    <button
                        v-if="['INPUT', 'FORWARD', 'OUTPUT'].includes(chain.name)"
                        type="button"
                        class="shrink-0 rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[10px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                        @click="deleteTarget = { chain: chain.name, spec: rule }"
                    >
                        Hapus
                    </button>
                </div>
                <p v-if="chain.rules.length === 0" class="px-1 py-3 text-center text-white/30">
                    Tidak ada rule di chain ini.
                </p>
            </div>
        </GlassCard>

        <GlassCard title="Tambah Rule">
            <form class="flex flex-wrap items-end gap-2" @submit.prevent="confirmAdd = true">
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Chain</span>
                    <select v-model="formChain" class="glass-input w-32 font-mono text-xs">
                        <option>INPUT</option>
                        <option>FORWARD</option>
                        <option>OUTPUT</option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Target</span>
                    <select v-model="formTarget" class="glass-input w-32 font-mono text-xs">
                        <option>ACCEPT</option>
                        <option>DROP</option>
                        <option>REJECT</option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Protokol</span>
                    <select v-model="formProto" class="glass-input w-28 font-mono text-xs">
                        <option value="tcp">tcp</option>
                        <option value="udp">udp</option>
                        <option value="icmp">icmp</option>
                        <option value="all">semua</option>
                    </select>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Sumber (opsional)</span>
                    <input
                        v-model="formSource"
                        type="text"
                        :placeholder="family === 'ipv6' ? '2001:db8::/32' : '192.0.2.0/24'"
                        spellcheck="false"
                        class="glass-input w-44 font-mono text-xs"
                    />
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Port tujuan (opsional)</span
                    >
                    <input
                        v-model="formDport"
                        type="text"
                        placeholder="443"
                        spellcheck="false"
                        class="glass-input w-32 font-mono text-xs"
                    />
                </label>
                <button
                    type="submit"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                >
                    Tambah rule…
                </button>
            </form>
            <p v-if="errors.chain" class="mt-2 text-xs text-rose-300">{{ errors.chain }}</p>
            <p class="mt-3 text-xs text-white/35">
                Rule ditambah di akhir chain pada tabel {{ table }} dan berlaku segera. Rule runtime ini hilang bila
                firewalld/flush me-reset tabel.
            </p>
        </GlassCard>

        <div
            v-if="confirmAdd"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAdd = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Tambah rule?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">
                    {{ binName }} -t {{ table }} -A {{ formChain
                    }}<template v-if="formProto !== 'all'"> -p {{ formProto }}</template
                    ><template v-if="formSource.trim()"> -s {{ formSource.trim() }}</template
                    ><template v-if="formDport.trim()"> --dport {{ formDport.trim() }}</template> -j {{ formTarget }}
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
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/70">{{ deleteTarget.spec }}</p>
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
    </AppLayout>
</template>
