<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface DbUser {
    user: string;
    host: string;
    plugin: string;
}

interface Props {
    user: string;
    hostname: string;
    users: DbUser[];
    privileges: string[];
    grantUser: string | null;
    grantHost: string | null;
    grants: string[];
}

defineProps<Props>();

const createUserForm = useForm({ username: '', host: 'localhost', password: '', privileges: '' });
const createPrivs = ref<string[]>(['SELECT']);

function submitCreateUser() {
    if (
        !window.confirm(
            `Buat pengguna database ${createUserForm.username}@${createUserForm.host} dengan izin: ${createPrivs.value.join(', ') || '(tidak ada)'}`,
        )
    ) {
        return;
    }

    createUserForm.privileges = createPrivs.value.join(',');
    createUserForm.post('/mysql/users/create', {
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
        '/mysql/users/drop',
        { username: dropUserTarget.value.user, host: dropUserTarget.value.host },
        {
            preserveScroll: true,
            onSuccess: () => {
                dropUserTarget.value = null;
            },
        },
    );
}

function viewGrants(entry: DbUser) {
    router.get('/mysql/grants', { grant_user: entry.user, grant_host: entry.host });
}
</script>

<template>
    <Head title="Pengguna Database" />

    <AppLayout :user="user" :hostname="hostname" title="Pengguna & Izin" subtitle="MariaDB">
        <GlassCard title="Pengguna Database">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[560px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Pengguna@Host</th>
                            <th class="px-2 py-2 font-medium">Plugin auth</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5 font-mono">
                        <tr
                            v-for="entry in users"
                            :key="entry.user + '@' + entry.host"
                            class="transition hover:bg-white/[0.03]"
                        >
                            <td class="px-2 py-2.5 text-white/80">{{ entry.user }}@{{ entry.host }}</td>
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
                                        v-if="
                                            !(entry.user === 'root' && entry.host === 'localhost') &&
                                            entry.user !== 'debian-sys-maint'
                                        "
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

            <div v-if="grantUser && grantHost" class="mt-5 rounded-2xl border border-white/10 bg-black/30 p-4">
                <p class="font-mono text-xs text-white/50">GRANTs untuk {{ grantUser }}@{{ grantHost }}</p>
                <pre
                    class="mt-2 overflow-x-auto whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-emerald-200/80"
                    >{{ grants.join('\n') || 'Tidak ada grant.' }}</pre>
            </div>

            <form class="mt-5 space-y-4 border-t border-white/10 pt-5" @submit.prevent="submitCreateUser">
                <p class="text-xs font-semibold uppercase tracking-wider text-white/50">Buat pengguna database</p>
                <div class="grid gap-3 sm:grid-cols-3">
                    <input
                        v-model="createUserForm.username"
                        type="text"
                        required
                        placeholder="username"
                        class="glass-input font-mono text-xs"
                    />
                    <input
                        v-model="createUserForm.host"
                        type="text"
                        required
                        placeholder="host: localhost / % / 127.0.0.1"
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
                <div class="flex flex-wrap gap-x-4 gap-y-2">
                    <label
                        v-for="priv in privileges"
                        :key="priv"
                        class="flex cursor-pointer items-center gap-1.5 text-xs text-white/60"
                    >
                        <input v-model="createPrivs" type="checkbox" :value="priv" class="glass-check" />
                        {{ priv }}
                    </label>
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
                    Pengguna
                    <span class="font-mono text-white/80">{{ dropUserTarget.user }}@{{ dropUserTarget.host }}</span> dan
                    seluruh izinnya akan dihapus.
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
