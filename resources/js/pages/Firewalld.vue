<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface ZoneInfo {
    zone: string;
    services: string[];
    ports: string[];
    sources: string[];
    target: string;
    interfaces: string[];
    active: boolean;
}

interface Props {
    user: string;
    hostname: string;
    running: boolean;
    defaultZone: string;
    zones: ZoneInfo[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const selectedName = ref(props.defaultZone || props.zones[0]?.zone || '');
const selected = computed(() => props.zones.find((zone) => zone.zone === selectedName.value) ?? null);

type RemoveKind = 'service' | 'port' | 'source';
const removeTarget = ref<{ kind: RemoveKind; item: string } | null>(null);
const newService = ref('');
const newPort = ref('');
const newPortProto = ref('tcp');
const newSource = ref('');

const defaultZonePick = ref(props.defaultZone);
const confirmDefault = ref(false);
const confirmReload = ref(false);

function submitRemove() {
    if (!selected.value || !removeTarget.value) return;
    const endpoints: Record<RemoveKind, string> = {
        service: '/firewalld/remove-service',
        port: '/firewalld/remove-port',
        source: '/firewalld/remove-source',
    };
    const kind = removeTarget.value.kind;
    const payload =
        kind === 'source'
            ? { zone: selected.value.zone, source: removeTarget.value.item }
            : { zone: selected.value.zone, item: removeTarget.value.item };
    router.post(endpoints[kind], payload, {
        preserveScroll: true,
        onSuccess: () => {
            removeTarget.value = null;
        },
    });
}

function submitAddService() {
    if (!selected.value || !newService.value.trim()) return;
    router.post(
        '/firewalld/add-service',
        { zone: selected.value.zone, item: newService.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                newService.value = '';
            },
        },
    );
}

function submitAddPort() {
    if (!selected.value || !newPort.value.trim()) return;
    router.post(
        '/firewalld/add-port',
        { zone: selected.value.zone, port: newPort.value.trim(), proto: newPortProto.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                newPort.value = '';
            },
        },
    );
}

function submitAddSource() {
    if (!selected.value || !newSource.value.trim()) return;
    router.post(
        '/firewalld/add-source',
        { zone: selected.value.zone, source: newSource.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                newSource.value = '';
            },
        },
    );
}

function submitDefaultZone() {
    router.post(
        '/firewalld/default-zone',
        { zone: defaultZonePick.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmDefault.value = false;
            },
        },
    );
}

function submitReload() {
    router.post(
        '/firewalld/reload',
        {},
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmReload.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="Firewalld" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Firewalld" subtitle="Sistem">
        <GlassCard title="Firewalld">
            <div class="flex flex-wrap items-end justify-between gap-3">
                <div>
                    <p class="text-sm text-white/70">
                        Status:
                        <span :class="running ? 'text-emerald-300' : 'text-rose-300'">{{
                            running ? 'running' : 'tidak berjalan'
                        }}</span>
                        · Zona default: <span class="font-mono text-white/85">{{ defaultZone }}</span>
                    </p>
                    <p class="mt-1 text-xs text-white/40">
                        Perubahan disimpan sebagai permanen lalu firewalld dimuat ulang (runtime = permanen).
                    </p>
                </div>
                <div class="flex flex-wrap items-end gap-2">
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Zona default baru</span
                        >
                        <select v-model="defaultZonePick" class="glass-input w-40 font-mono text-xs">
                            <option v-for="zone in zones" :key="zone.zone" :value="zone.zone">{{ zone.zone }}</option>
                        </select>
                    </label>
                    <button
                        type="button"
                        :disabled="defaultZonePick === defaultZone"
                        class="rounded-xl border border-white/10 bg-white/5 px-3 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:opacity-40"
                        @click="confirmDefault = true"
                    >
                        Terapkan
                    </button>
                    <button
                        type="button"
                        class="rounded-xl border border-amber-400/25 bg-amber-400/10 px-3 py-2.5 text-xs font-medium text-amber-200 transition hover:bg-amber-400/20"
                        @click="confirmReload = true"
                    >
                        Reload firewalld
                    </button>
                </div>
            </div>
            <p v-if="errors.zone" class="mt-2 text-xs text-rose-300">{{ errors.zone }}</p>

            <div class="mt-4 flex flex-wrap gap-1.5">
                <button
                    v-for="zone in zones"
                    :key="zone.zone"
                    type="button"
                    class="rounded-lg border px-3 py-2 font-mono text-xs transition"
                    :class="
                        zone.zone === selectedName
                            ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                            : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                    "
                    @click="selectedName = zone.zone"
                >
                    {{ zone.zone }}<span v-if="zone.active" class="text-emerald-300"> ●</span>
                </button>
            </div>
        </GlassCard>

        <template v-if="selected">
            <GlassCard :title="`Zona: ${selected.zone}`">
                <div class="mb-4 flex flex-wrap gap-2 text-[11px]">
                    <span
                        class="rounded-full px-2.5 py-1"
                        :class="
                            selected.active
                                ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                : 'border border-white/10 bg-white/5 text-white/40'
                        "
                    >
                        {{
                            selected.active
                                ? `aktif${selected.interfaces.length ? ` · ${selected.interfaces.join(', ')}` : ''}`
                                : 'tidak aktif'
                        }}
                    </span>
                    <span
                        v-if="selected.zone === defaultZone"
                        class="rounded-full border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-indigo-200"
                    >
                        zona default
                    </span>
                    <span
                        v-if="selected.target"
                        class="rounded-full border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-white/50"
                    >
                        target: {{ selected.target }}
                    </span>
                </div>

                <h3 class="mb-2 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">Layanan</h3>
                <div class="flex flex-wrap gap-1.5">
                    <span
                        v-for="service in selected.services"
                        :key="service"
                        class="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-white/70"
                    >
                        {{ service }}
                        <button
                            type="button"
                            class="text-rose-300 transition hover:text-white"
                            title="Hapus layanan"
                            @click="removeTarget = { kind: 'service', item: service }"
                        >
                            ×
                        </button>
                    </span>
                    <span v-if="selected.services.length === 0" class="text-xs text-white/30">Tidak ada layanan.</span>
                </div>
                <form class="mt-3 flex flex-wrap items-end gap-2" @submit.prevent="submitAddService">
                    <input
                        v-model="newService"
                        type="text"
                        placeholder="nama layanan, mis. https"
                        spellcheck="false"
                        class="glass-input w-52 font-mono text-xs"
                    />
                    <button
                        type="submit"
                        :disabled="!newService.trim()"
                        class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-2 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-50"
                    >
                        Tambah layanan
                    </button>
                    <p v-if="errors.item" class="w-full text-xs text-rose-300">{{ errors.item }}</p>
                </form>

                <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">Port</h3>
                <div class="flex flex-wrap gap-1.5">
                    <span
                        v-for="port in selected.ports"
                        :key="port"
                        class="inline-flex items-center gap-1.5 rounded-full border border-cyan-400/20 bg-cyan-400/[0.08] px-2.5 py-1 font-mono text-[11px] text-cyan-200"
                    >
                        {{ port }}
                        <button
                            type="button"
                            class="text-rose-300 transition hover:text-white"
                            title="Tutup port"
                            @click="removeTarget = { kind: 'port', item: port }"
                        >
                            ×
                        </button>
                    </span>
                    <span v-if="selected.ports.length === 0" class="text-xs text-white/30">Tidak ada port khusus.</span>
                </div>
                <form class="mt-3 flex flex-wrap items-end gap-2" @submit.prevent="submitAddPort">
                    <input
                        v-model="newPort"
                        type="text"
                        placeholder="443 atau 8000-9000"
                        spellcheck="false"
                        class="glass-input w-44 font-mono text-xs"
                    />
                    <select v-model="newPortProto" class="glass-input w-24 font-mono text-xs">
                        <option value="tcp">tcp</option>
                        <option value="udp">udp</option>
                    </select>
                    <button
                        type="submit"
                        :disabled="!newPort.trim()"
                        class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-2 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-50"
                    >
                        Buka port
                    </button>
                    <p v-if="errors.port" class="w-full text-xs text-rose-300">{{ errors.port }}</p>
                </form>

                <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                    Sumber (source)
                </h3>
                <div class="flex flex-wrap gap-1.5">
                    <span
                        v-for="source in selected.sources"
                        :key="source"
                        class="inline-flex items-center gap-1.5 rounded-full border border-fuchsia-400/20 bg-fuchsia-400/[0.08] px-2.5 py-1 font-mono text-[11px] text-fuchsia-200"
                    >
                        {{ source }}
                        <button
                            type="button"
                            class="text-rose-300 transition hover:text-white"
                            title="Hapus sumber"
                            @click="removeTarget = { kind: 'source', item: source }"
                        >
                            ×
                        </button>
                    </span>
                    <span v-if="selected.sources.length === 0" class="text-xs text-white/30"
                        >Tidak ada sumber khusus (zona berlaku untuk semua antarmuka terikat).</span
                    >
                </div>
                <form class="mt-3 flex flex-wrap items-end gap-2" @submit.prevent="submitAddSource">
                    <input
                        v-model="newSource"
                        type="text"
                        placeholder="192.0.2.0/24"
                        spellcheck="false"
                        class="glass-input w-52 font-mono text-xs"
                    />
                    <button
                        type="submit"
                        :disabled="!newSource.trim()"
                        class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-2 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-50"
                    >
                        Tambah sumber
                    </button>
                    <p v-if="errors.source" class="w-full text-xs text-rose-300">{{ errors.source }}</p>
                </form>
            </GlassCard>
        </template>

        <div
            v-if="removeTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="removeTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus dari zona?</h2>
                <p class="mt-2 text-sm text-white/50">
                    <span class="font-mono text-white/80">{{ removeTarget.item }}</span>
                    akan dihapus dari zona <span class="font-mono text-white/80">{{ selectedName }}</span> dan berlaku
                    setelah firewalld dimuat ulang.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="removeTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitRemove"
                    >
                        Hapus
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmDefault"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmDefault = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ubah zona default?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Zona default menjadi <span class="font-mono text-white/80">{{ defaultZonePick }}</span>. Antarmuka
                    tanpa zona terikat akan memakai zona ini.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmDefault = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitDefaultZone"
                    >
                        Terapkan
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmReload"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmReload = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Reload firewalld?</h2>
                <p class="mt-2 text-sm text-white/50">
                    Konfigurasi permanen diterapkan ulang. Koneksi aktif umumnya tetap, sesi mungkin terputus sesaat.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmReload = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-amber-500/25 transition hover:brightness-110"
                        @click="submitReload"
                    >
                        Reload
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
