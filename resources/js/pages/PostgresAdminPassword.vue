<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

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
}

const props = defineProps<Props>();

const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const adminForm = useForm({ password: '', password_confirmation: '', cluster: props.selectedCluster });
const confirmAdmin = ref(false);

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/admin-password', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function submitAdminPassword() {
    adminForm.post('/postgres/admin-password', {
        preserveScroll: true,
        onSuccess: () => {
            confirmAdmin.value = false;
            adminForm.reset('password', 'password_confirmation');
        },
    });
}
</script>

<template>
    <Head title="Password Admin Database" />

    <AppLayout :user="user" :hostname="hostname" title="Password Admin" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <div class="mx-auto w-full max-w-xl">
            <GlassCard title="Ganti Password Admin">
                <p class="text-xs leading-relaxed text-white/40">
                    Mengubah password role `postgres`. Aplikasi yang memakai password root lama harus diperbarui setelah
                    ini.
                </p>
                <form class="mt-4 space-y-3" @submit.prevent="confirmAdmin = true">
                    <input
                        v-model="adminForm.password"
                        type="password"
                        autocomplete="new-password"
                        placeholder="Password admin baru"
                        class="glass-input text-xs"
                    />
                    <input
                        v-model="adminForm.password_confirmation"
                        type="password"
                        autocomplete="new-password"
                        placeholder="Konfirmasi password baru"
                        class="glass-input text-xs"
                    />
                    <p v-if="errors.password" class="text-xs text-rose-300">{{ errors.password }}</p>
                    <p v-if="errors.password_confirmation" class="text-xs text-rose-300">
                        {{ errors.password_confirmation }}
                    </p>
                    <button
                        type="submit"
                        :disabled="adminForm.processing"
                        class="rounded-xl bg-rose-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Ganti password admin…
                    </button>
                </form>
            </GlassCard>
        </div>

        <div
            v-if="confirmAdmin"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmAdmin = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ganti password admin PostgreSQL?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Password role `postgres` akan diubah. Aplikasi yang memakai password root lama (termasuk skrip yang
                    memakai kredensial root) akan kehilangan akses sampai diperbarui.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmAdmin = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="adminForm.processing"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitAdminPassword"
                    >
                        Ganti password
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
