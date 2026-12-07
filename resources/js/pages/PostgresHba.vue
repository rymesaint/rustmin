<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface HbaRule {
    line: number;
    kind: string;
    database: string;
    user: string;
    address: string;
    netmask: string;
    method: string;
    error: string;
}

interface ClusterInfo {
    version: string;
    port: string;
    status: string;
}

interface Props {
    user: string;
    hostname: string;
    clusters: ClusterInfo[];
    selectedCluster: string;
    rules: HbaRule[];
    hbaFile: string;
}

const props = defineProps<Props>();
const page = usePage();

const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const form = useForm({
    kind: 'host',
    database: 'all',
    user: 'all',
    address: '127.0.0.1/32',
    method: 'scram-sha-256',
    cluster: props.selectedCluster,
});

const confirmAdd = ref(false);
const deleteTarget = ref<HbaRule | null>(null);

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/pg-hba', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function submitAdd() {
    form.post('/postgres/pg-hba/add', {
        preserveScroll: true,
        onSuccess: () => {
            confirmAdd.value = false;
        },
    });
}

function submitDelete() {
    if (!deleteTarget.value) {
        return;
    }

    router.post(
        '/postgres/pg-hba/delete',
        { line: deleteTarget.value.line, cluster: props.selectedCluster },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
            },
        },
    );
}

function addressLabel(rule: HbaRule): string {
    if (rule.kind === 'local') {
        return 'unix socket';
    }
    if (!rule.address) {
        return '—';
    }
    return rule.netmask && rule.netmask !== '0.0.0.0' && rule.netmask !== '::'
        ? `${rule.address}/${rule.netmask}`
        : rule.address;
}
</script>

<template>
    <Head title="Allowed Hosts (pg_hba)" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Allowed Hosts" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <GlassCard title="Aturan pg_hba.conf">
            <template #actions>
                <span class="font-mono text-[11px] text-white/30">{{ hbaFile || 'pg_hba.conf' }}</span>
            </template>
            <p class="mb-4 text-xs leading-relaxed text-white/40">
                Urutan dibaca dari atas ke bawah — baris **pertama yang cocok** yang dipakai. Perubahan langsung dimuat
                ulang (`pg_reload_conf`) setelah validasi; backup file lama disimpan otomatis.
            </p>
            <div class="overflow-x-auto">
                <table class="w-full min-w-[820px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Baris</th>
                            <th class="px-2 py-2 font-medium">Tipe</th>
                            <th class="px-2 py-2 font-medium">Database</th>
                            <th class="px-2 py-2 font-medium">User</th>
                            <th class="px-2 py-2 font-medium">Alamat</th>
                            <th class="px-2 py-2 font-medium">Metode</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr v-for="rule in rules" :key="rule.line" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 text-white/40">{{ rule.line }}</td>
                            <td class="px-2 py-2.5 text-white/70">{{ rule.kind }}</td>
                            <td class="px-2 py-2.5 text-white/70">{{ rule.database || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/70">{{ rule.user || '—' }}</td>
                            <td class="px-2 py-2.5 text-white/60">
                                {{ addressLabel(rule) }}
                                <span v-if="rule.error" class="block text-rose-300" :title="rule.error"
                                    >error: {{ rule.error }}</span
                                >
                            </td>
                            <td class="px-2 py-2.5 text-white/60">{{ rule.method || '—' }}</td>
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
                            <td colspan="7" class="px-2 py-6 text-center text-white/30">Tidak ada aturan terbaca.</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <GlassCard title="Tambah Aturan Allowed Hosts">
            <form class="grid gap-3 sm:grid-cols-2 xl:grid-cols-5" @submit.prevent="confirmAdd = true">
                <select v-model="form.kind" class="glass-input font-mono text-xs">
                    <option value="local">local (unix socket)</option>
                    <option value="host">host (TCP)</option>
                    <option value="hostssl">hostssl (TCP + SSL)</option>
                    <option value="hostnossl">hostnossl (TCP tanpa SSL)</option>
                </select>
                <input
                    v-model="form.database"
                    type="text"
                    required
                    placeholder="database (all)"
                    class="glass-input font-mono text-xs"
                />
                <input
                    v-model="form.user"
                    type="text"
                    required
                    placeholder="user (all)"
                    class="glass-input font-mono text-xs"
                />
                <input
                    v-model="form.address"
                    type="text"
                    placeholder="127.0.0.1/32"
                    class="glass-input font-mono text-xs"
                    :disabled="form.kind === 'local'"
                />
                <select v-model="form.method" class="glass-input font-mono text-xs">
                    <option value="scram-sha-256">scram-sha-256</option>
                    <option value="md5">md5</option>
                    <option value="trust">trust ⚠</option>
                    <option value="reject">reject</option>
                    <option value="peer">peer</option>
                    <option value="ident">ident</option>
                    <option value="password">password</option>
                </select>
                <div class="sm:col-span-2 xl:col-span-5">
                    <button
                        type="submit"
                        :disabled="form.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Tambah aturan
                    </button>
                    <p v-if="errors.method" class="mt-2 text-xs text-rose-300">{{ errors.method }}</p>
                    <p class="mt-2 text-[11px] text-white/30">
                        Metode `trust` tidak meminta password — hanya untuk jaringan sangat tepercaya. Database/user
                        bisa daftar koma (mis. `db1,db2`); alamat memakai CIDR (`203.0.113.0/24`).
                    </p>
                </div>
            </form>
        </GlassCard>

        <div
            v-if="confirmAdd"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAdd = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Tambahkan aturan pg_hba?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">
                    {{ form.kind }} {{ form.database }} {{ form.user }}
                    <span v-if="form.kind !== 'local'">{{ form.address }}</span>
                    {{ form.method }}
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Aturan ditambahkan ke akhir file dan langsung dimuat ulang. Perhatikan baris pertama yang cocok yang
                    berlaku — aturan baru di akhir file tidak akan terpakai bila aturan sebelumnya sudah cocok untuk
                    koneksi yang sama.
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
                        :disabled="form.processing"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitAdd"
                    >
                        {{ form.processing ? 'Menambahkan…' : 'Tambahkan aturan' }}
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
                <h2 class="text-lg font-semibold">Hapus aturan?</h2>
                <p class="mt-2 break-all font-mono text-xs leading-relaxed text-white/60">
                    baris {{ deleteTarget.line }}: {{ deleteTarget.kind }} {{ deleteTarget.database }}
                    {{ deleteTarget.user }} {{ deleteTarget.address }} {{ deleteTarget.method }}
                </p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Koneksi yang hanya diizinkan oleh aturan ini akan ditolak setelah aturan dihapus dan konfigurasi
                    dimuat ulang.
                </p>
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
                        Hapus aturan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
