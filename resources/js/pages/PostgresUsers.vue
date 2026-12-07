<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';
import { ref, computed } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface DbUser {
    user: string;
    host: string;
    plugin: string;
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
    users: DbUser[];
    grantUser: string | null;
    grants: string[];
}

const props = defineProps<Props>();

const createUserForm = useForm({ username: '', password: '', cluster: props.selectedCluster });

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/users', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function submitCreateUser() {
    if (!window.confirm(`Buat role PostgreSQL ${createUserForm.username} dengan LOGIN?`)) {
        return;
    }

    createUserForm.post('/postgres/users/create', {
        preserveScroll: true,
        onSuccess: () => createUserForm.reset('username', 'password'),
    });
}

const dropUserTarget = ref<DbUser | null>(null);

function submitDropUser() {
    if (!dropUserTarget.value) {
        return;
    }

    router.post(
        '/postgres/users/drop',
        { username: dropUserTarget.value.user, cluster: props.selectedCluster },
        {
            preserveScroll: true,
            onSuccess: () => {
                dropUserTarget.value = null;
            },
        },
    );
}

function viewGrants(entry: DbUser) {
    router.get('/postgres/grants', { grant_user: entry.user });
}
</script>

<template>
    <Head title="Pengguna Database" />

    <AppLayout :user="user" :hostname="hostname" title="Pengguna & Izin" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <GlassCard title="Pengguna Database">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[560px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Pengguna@Host</th>
                            <th class="px-2 py-2 font-medium">Atribut role</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="entry in users"
                            :key="entry.user + '@' + entry.host"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="px-2 py-2.5 text-white/80">{{ entry.user }}</td>
                            <td class="px-2 py-2.5 text-white/50">{{ entry.plugin }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex justify-end gap-1.5">
                                    <button
                                        type="button"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                        @click="viewGrants(entry)"
                                    >
                                        Grants
                                    </button>
                                    <button
                                        v-if="entry.user !== 'postgres'"
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="dropUserTarget = entry"
                                    >
                                        Drop
                                    </button>
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div v-if="grantUser" class="mt-5 rounded-2xl border border-white/10 bg-black/30 p-4">
                <p class="font-mono text-xs text-white/50">GRANTs untuk {{ grantUser }}</p>
                <pre
                    class="mt-2 overflow-x-auto whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-emerald-200/80"
                    >{{ grants.join('\n') || 'Tidak ada grant.' }}</pre>
            </div>

            <form class="mt-5 space-y-4 border-t border-white/10 pt-5" @submit.prevent="submitCreateUser">
                <p class="text-xs font-semibold uppercase tracking-wider text-white/50">Buat role PostgreSQL</p>
                <div class="grid gap-3 sm:grid-cols-2">
                    <input
                        v-model="createUserForm.username"
                        type="text"
                        required
                        placeholder="username"
                        class="glass-input font-mono text-xs"
                    />
                    <input
                        v-model="createUserForm.password"
                        type="password"
                        autocomplete="new-password"
                        placeholder="Password (opsional)"
                        class="glass-input text-xs"
                    />
                </div>
                <p v-if="createUserForm.errors.username" class="text-xs text-rose-300">
                    {{ createUserForm.errors.username }}
                </p>
                <button
                    type="submit"
                    :disabled="createUserForm.processing"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                >
                    Buat pengguna
                </button>
            </form>
        </GlassCard>

        <div
            v-if="dropUserTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="dropUserTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Drop pengguna database?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Pengguna <span class="font-mono text-white/80">{{ dropUserTarget.user }}</span> dan seluruh izinnya
                    akan dihapus.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="dropUserTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDropUser"
                    >
                        Drop pengguna
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
