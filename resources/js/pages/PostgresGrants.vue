<script setup lang="ts">
import { Head, Link, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface DbUser {
    user: string;
    host: string;
    plugin: string;
}

interface DatabaseInfo {
    name: string;
    tables: number;
    views: number;
    indexes: number;
    size_mb: number;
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
    databases: DatabaseInfo[];
    privileges: string[];
    grantUser: string | null;
    grants: string[];
}

const props = defineProps<Props>();
const page = usePage();

const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const userHostOptions = computed(() => props.users.map((entry) => ({ value: entry.user, label: entry.user })));

const grantTarget = ref(props.grantUser ?? '');

const clusterOptions = computed(() =>
    props.clusters.map((cluster) => ({
        value: cluster.version,
        label: `PostgreSQL ${cluster.version} — port ${cluster.port} (${cluster.status})`,
    })),
);

function switchCluster(version: string) {
    router.get('/postgres/grants', { cluster: version }, { preserveState: true, preserveScroll: true });
}

function viewGrants(value: string) {
    router.get('/postgres/grants', { grant_user: value }, { preserveState: true, preserveScroll: true });
}

const grantForm = useForm({
    username: '',
    scope: 'database',
    action: 'grant',
    db: '',
    schema: '',
    table: '',
    columns: '',
    privileges: '',
    grant_option: '0',
    cluster: props.selectedCluster,
});
const grantPrivs = ref<string[]>(['SELECT']);

function submitGrant(action: 'grant' | 'revoke') {
    if (grantPrivs.value.length === 0) {
        window.alert('Pilih minimal satu izin.');
        return;
    }

    const scopeText =
        grantForm.scope === 'global'
            ? 'semua database (*.*)'
            : grantForm.scope === 'database'
              ? `database ${grantForm.db}`
              : grantForm.scope === 'schema'
                ? `schema ${grantForm.schema} di database ${grantForm.db}`
                : grantForm.scope === 'table'
                  ? `tabel ${grantForm.db}.${grantForm.table}`
                  : `kolom ${grantForm.columns} pada ${grantForm.db}.${grantForm.table}`;

    if (
        !window.confirm(
            `${action === 'grant' ? 'Berikan' : 'Cabut'} izin [${grantPrivs.value.join(', ')}] atas ${scopeText} kepada ${grantForm.username}?`,
        )
    ) {
        return;
    }

    grantForm.action = action;
    grantForm.privileges = grantPrivs.value.join(',');
    grantForm.post('/postgres/grants', { preserveScroll: true });
}
</script>

<template>
    <Head title="Grant Editor" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Grant Editor" subtitle="PostgreSQL">
        <div class="flex flex-wrap items-center gap-3">
            <span class="text-xs uppercase tracking-wider text-white/40">Cluster PostgreSQL</span>
            <SearchableSelect
                :model-value="selectedCluster"
                :options="clusterOptions"
                class="w-72"
                @update:model-value="switchCluster"
            />
        </div>
        <Link
            href="/postgres/users"
            class="inline-block rounded-xl border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
        >
            Kembali ke Pengguna & Izin
        </Link>

        <GlassCard title="Atur Izin (Grant / Revoke)">
            <div class="space-y-4">
                <div class="grid gap-3 sm:grid-cols-2">
                    <SearchableSelect
                        :model-value="grantTarget"
                        :options="userHostOptions"
                        placeholder="Pilih role…"
                        @update:model-value="
                            (value) => {
                                grantTarget = value;
                                grantForm.username = value;
                                viewGrants(value);
                            }
                        "
                    />
                    <select v-model="grantForm.scope" class="glass-input text-xs">
                        <option value="global">Global (*.*)</option>
                        <option value="database">Database (db.*)</option>
                        <option value="schema">Schema</option>
                        <option value="table">Tabel (db.tabel)</option>
                        <option value="field">Field (db.tabel kolom)</option>
                    </select>
                </div>
                <div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
                    <input
                        v-model="grantForm.db"
                        type="text"
                        placeholder="database"
                        class="glass-input font-mono text-xs"
                        :disabled="grantForm.scope === 'global'"
                    />
                    <input
                        v-model="grantForm.schema"
                        type="text"
                        placeholder="schema (public)"
                        class="glass-input font-mono text-xs"
                        :disabled="grantForm.scope === 'global' || grantForm.scope === 'database'"
                    />
                    <input
                        v-model="grantForm.table"
                        type="text"
                        placeholder="tabel"
                        class="glass-input font-mono text-xs"
                        :disabled="
                            grantForm.scope === 'global' ||
                            grantForm.scope === 'database' ||
                            grantForm.scope === 'schema'
                        "
                    />
                    <input
                        v-model="grantForm.columns"
                        type="text"
                        placeholder="kolom1,kolom2"
                        class="glass-input font-mono text-xs"
                        :disabled="grantForm.scope !== 'field'"
                    />
                </div>
                <div class="flex flex-wrap gap-x-4 gap-y-2">
                    <label
                        v-for="priv in privileges"
                        :key="priv"
                        class="flex cursor-pointer items-center gap-1.5 text-xs text-white/60"
                    >
                        <input v-model="grantPrivs" type="checkbox" :value="priv" class="glass-check" />
                        {{ priv }}
                    </label>
                </div>
                <label class="flex cursor-pointer items-center gap-2 text-xs text-white/60">
                    <input
                        v-model="grantForm.grant_option"
                        type="checkbox"
                        true-value="1"
                        false-value="0"
                        class="glass-check"
                    />
                    WITH GRANT OPTION
                </label>
                <div class="flex flex-wrap gap-2">
                    <button
                        type="button"
                        :disabled="grantForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitGrant('grant')"
                    >
                        Berikan izin
                    </button>
                    <button
                        type="button"
                        :disabled="grantForm.processing"
                        class="rounded-xl border border-rose-400/25 bg-rose-400/10 px-4 py-2.5 text-xs font-semibold text-rose-200 transition hover:bg-rose-400/20 disabled:opacity-60"
                        @click="submitGrant('revoke')"
                    >
                        Cabut izin
                    </button>
                </div>
                <p v-if="errors.privileges" class="text-xs text-rose-300">{{ errors.privileges }}</p>
            </div>
        </GlassCard>

        <GlassCard v-if="grantUser" title="Grants saat ini">
            <p class="font-mono text-xs text-white/50">{{ grantUser }}</p>
            <pre
                class="mt-3 overflow-x-auto whitespace-pre-wrap rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-emerald-200/80"
                >{{ grants.join('\n') || 'Tidak ada grant.' }}</pre>
        </GlassCard>
    </AppLayout>
</template>
