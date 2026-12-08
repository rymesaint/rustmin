<script setup lang="ts">
import { Head, Link, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface LocalUser {
    username: string;
    uid: number;
    gid: number;
    group: string;
    gecos: string;
    home: string;
    shell: string;
}

interface LocalGroup {
    name: string;
    gid: number;
    members: string[];
}

interface Props {
    user: string;
    hostname: string;
    users: LocalUser[];
    groups: LocalGroup[];
    shells: string[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const pageErrors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const search = ref('');
const showSystem = ref(false);

const filteredUsers = computed(() => {
    const query = search.value.trim().toLowerCase();

    return props.users.filter((user) => {
        if (!showSystem.value && user.uid < 1000) {
            return false;
        }

        return (
            query === '' ||
            user.username.toLowerCase().includes(query) ||
            user.gecos.toLowerCase().includes(query) ||
            user.shell.toLowerCase().includes(query)
        );
    });
});

const filteredGroups = computed(() => {
    const query = search.value.trim().toLowerCase();

    return props.groups.filter((group) => {
        if (!showSystem.value && group.gid < 1000) {
            return false;
        }

        return query === '' || group.name.toLowerCase().includes(query);
    });
});

const primaryGids = computed(() => new Set(props.users.map((user) => user.gid)));

const shellOptions = computed(() => props.shells.map((shell) => ({ value: shell, label: shell })));

function isManageable(user: LocalUser): boolean {
    return user.uid >= 1000 && user.username !== 'nobody';
}

function canSetSystemPassword(user: LocalUser): boolean {
    return user.username !== 'nobody' && (user.uid >= 1000 || user.username === 'root');
}

function needsCurrentPassword(user: LocalUser): boolean {
    return user.username === 'root' || user.username === props.user;
}

const createUserForm = useForm({
    username: '',
    gecos: '',
    shell: '/bin/bash',
    create_home: '1',
    password: '',
});

const createGroupForm = useForm({ name: '' });

const deleteTarget = ref<LocalUser | null>(null);
const deleteHome = ref(false);
const deleteGroupTarget = ref<LocalGroup | null>(null);
const passwordTarget = ref<LocalUser | null>(null);
const confirmCreateUser = ref(false);
const confirmCreateGroup = ref(false);

const passwordForm = useForm({
    username: '',
    password: '',
    password_confirmation: '',
    current_password: '',
});

function openPassword(user: LocalUser) {
    passwordTarget.value = user;
    passwordForm.username = user.username;
    passwordForm.reset('password', 'password_confirmation', 'current_password');
}

function submitPassword() {
    passwordForm.post('/users/password', {
        preserveScroll: true,
        onSuccess: () => {
            passwordTarget.value = null;
        },
        onFinish: () => passwordForm.reset('password', 'password_confirmation', 'current_password'),
    });
}

function submitDeleteUser() {
    if (!deleteTarget.value) {
        return;
    }

    router.post(
        '/users/delete',
        { username: deleteTarget.value.username, delete_home: deleteHome.value ? '1' : '0' },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteTarget.value = null;
                deleteHome.value = false;
            },
        },
    );
}

function submitDeleteGroup() {
    if (!deleteGroupTarget.value) {
        return;
    }

    router.post(
        '/groups/delete',
        { name: deleteGroupTarget.value.name },
        {
            preserveScroll: true,
            onSuccess: () => {
                deleteGroupTarget.value = null;
            },
        },
    );
}

function submitCreateUser() {
    createUserForm.post('/users/create', {
        preserveScroll: true,
        onSuccess: () => {
            confirmCreateUser.value = false;
            createUserForm.reset('username', 'gecos', 'password');
        },
    });
}

function submitCreateGroup() {
    createGroupForm.post('/groups/create', {
        preserveScroll: true,
        onSuccess: () => {
            confirmCreateGroup.value = false;
            createGroupForm.reset('name');
        },
    });
}
</script>

<template>
    <Head title="Pengguna & Grup" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Pengguna & Grup" subtitle="Akun Lokal">
        <div class="flex flex-wrap items-center gap-3">
            <input
                v-model="search"
                type="search"
                placeholder="Cari pengguna atau grup…"
                class="glass-input w-full sm:w-72"
            />
            <label class="flex cursor-pointer items-center gap-2 text-xs text-white/50">
                <input v-model="showSystem" type="checkbox" class="h-4 w-4 glass-check" />
                Tampilkan akun sistem
            </label>
            <span class="text-xs text-white/30">
                {{ filteredUsers.length }} pengguna · {{ filteredGroups.length }} grup
            </span>
        </div>

        <GlassCard title="Local Users">
            <div class="overflow-x-auto">
                <table class="w-full min-w-[720px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="px-2 py-2 font-medium">Username</th>
                            <th class="px-2 py-2 font-medium">UID</th>
                            <th class="px-2 py-2 font-medium">Grup</th>
                            <th class="px-2 py-2 font-medium">Nama</th>
                            <th class="px-2 py-2 font-medium">Home</th>
                            <th class="px-2 py-2 font-medium">Shell</th>
                            <th class="px-2 py-2 text-right font-medium">Aksi</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5">
                        <tr v-for="user in filteredUsers" :key="user.username" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2.5 font-mono text-white/80">
                                {{ user.username }}
                                <span
                                    v-if="user.username === props.user"
                                    class="ml-1 rounded-md border border-indigo-400/25 bg-indigo-400/10 px-1.5 py-0.5 text-[10px] text-indigo-200"
                                >
                                    kamu
                                </span>
                            </td>
                            <td class="px-2 py-2.5 font-mono text-white/40">{{ user.uid }}</td>
                            <td class="px-2 py-2.5 text-white/60">{{ user.group || user.gid }}</td>
                            <td class="max-w-40 truncate px-2 py-2.5 text-white/50">{{ user.gecos || '—' }}</td>
                            <td class="px-2 py-2.5 font-mono text-white/50">{{ user.home }}</td>
                            <td class="px-2 py-2.5 font-mono text-white/50">{{ user.shell }}</td>
                            <td class="px-2 py-2.5">
                                <div class="flex flex-wrap items-center justify-end gap-1.5">
                                    <Link
                                        v-if="user.username === props.user"
                                        href="/account/password"
                                        class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                    >
                                        Password panel
                                    </Link>
                                    <button
                                        v-if="canSetSystemPassword(user)"
                                        type="button"
                                        class="rounded-md border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-[11px] font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                                        @click="openPassword(user)"
                                    >
                                        Password SSH
                                    </button>
                                    <button
                                        v-if="isManageable(user) && user.username !== props.user"
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="deleteTarget = user"
                                    >
                                        Hapus
                                    </button>
                                    <span
                                        v-if="!canSetSystemPassword(user) && user.username !== props.user"
                                        class="text-[11px] text-white/25"
                                    >
                                        sistem
                                    </span>
                                </div>
                            </td>
                        </tr>
                        <tr v-if="filteredUsers.length === 0">
                            <td colspan="7" class="px-2 py-6 text-center text-white/30">
                                Tidak ada pengguna yang cocok.
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Buat Pengguna Lokal">
                <form class="space-y-4" @submit.prevent="confirmCreateUser = true">
                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="new-username"
                        >
                            Username
                        </label>
                        <input
                            id="new-username"
                            v-model="createUserForm.username"
                            type="text"
                            required
                            class="glass-input font-mono"
                        />
                        <p v-if="createUserForm.errors.username" class="mt-1.5 text-xs text-rose-300">
                            {{ createUserForm.errors.username }}
                        </p>
                    </div>

                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="new-gecos"
                        >
                            Nama lengkap
                        </label>
                        <input id="new-gecos" v-model="createUserForm.gecos" type="text" class="glass-input" />
                        <p v-if="createUserForm.errors.gecos" class="mt-1.5 text-xs text-rose-300">
                            {{ createUserForm.errors.gecos }}
                        </p>
                    </div>

                    <div class="grid gap-4 sm:grid-cols-2">
                        <div>
                            <label
                                class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                                for="new-shell"
                            >
                                Shell
                            </label>
                            <SearchableSelect id="new-shell" v-model="createUserForm.shell" :options="shellOptions" />
                            <p v-if="createUserForm.errors.shell" class="mt-1.5 text-xs text-rose-300">
                                {{ createUserForm.errors.shell }}
                            </p>
                        </div>
                        <div>
                            <label
                                class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                                for="new-password"
                            >
                                Password (opsional)
                            </label>
                            <input
                                id="new-password"
                                v-model="createUserForm.password"
                                type="password"
                                autocomplete="new-password"
                                class="glass-input"
                            />
                            <p v-if="createUserForm.errors.password" class="mt-1.5 text-xs text-rose-300">
                                {{ createUserForm.errors.password }}
                            </p>
                        </div>
                    </div>

                    <label class="flex cursor-pointer items-center gap-2 text-xs text-white/60">
                        <input
                            v-model="createUserForm.create_home"
                            type="checkbox"
                            true-value="1"
                            false-value="0"
                            class="h-4 w-4 glass-check"
                        />
                        Buat direktori home
                    </label>

                    <button
                        type="submit"
                        :disabled="createUserForm.processing"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                        Buat pengguna
                    </button>
                </form>
            </GlassCard>

            <div class="space-y-4">
                <GlassCard title="Local Groups">
                    <div class="overflow-x-auto">
                        <table class="w-full min-w-[420px] text-left text-xs">
                            <thead>
                                <tr class="border-b border-white/10 text-white/35">
                                    <th class="px-2 py-2 font-medium">Grup</th>
                                    <th class="px-2 py-2 font-medium">GID</th>
                                    <th class="px-2 py-2 font-medium">Anggota</th>
                                    <th class="px-2 py-2 text-right font-medium">Aksi</th>
                                </tr>
                            </thead>
                            <tbody class="divide-y divide-white/5">
                                <tr
                                    v-for="group in filteredGroups"
                                    :key="group.name"
                                    class="transition hover:bg-white/[0.03]"
                                >
                                    <td class="px-2 py-2.5 font-mono text-white/80">{{ group.name }}</td>
                                    <td class="px-2 py-2.5 font-mono text-white/40">{{ group.gid }}</td>
                                    <td class="max-w-48 truncate px-2 py-2.5 font-mono text-white/50">
                                        {{ group.members.join(', ') || '—' }}
                                    </td>
                                    <td class="px-2 py-2.5 text-right">
                                        <button
                                            v-if="group.gid >= 1000 && !primaryGids.has(group.gid)"
                                            type="button"
                                            class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                            @click="deleteGroupTarget = group"
                                        >
                                            Hapus
                                        </button>
                                        <span v-else class="text-[11px] text-white/25">
                                            {{ primaryGids.has(group.gid) ? 'grup utama' : 'sistem' }}
                                        </span>
                                    </td>
                                </tr>
                                <tr v-if="filteredGroups.length === 0">
                                    <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                        Tidak ada grup yang cocok.
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </GlassCard>

                <GlassCard title="Buat Grup Lokal">
                    <form class="flex flex-col gap-2 sm:flex-row" @submit.prevent="confirmCreateGroup = true">
                        <input
                            v-model="createGroupForm.name"
                            type="text"
                            required
                            placeholder="nama-grup"
                            class="glass-input flex-1 font-mono text-xs"
                        />
                        <button
                            type="submit"
                            :disabled="createGroupForm.processing"
                            class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                        >
                            Buat grup
                        </button>
                    </form>
                    <p v-if="createGroupForm.errors.name" class="mt-2 text-xs text-rose-300">
                        {{ createGroupForm.errors.name }}
                    </p>
                </GlassCard>
            </div>
        </div>

        <div
            v-if="confirmCreateUser"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmCreateUser = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat pengguna?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Pengguna <span class="font-mono text-white/80">{{ createUserForm.username }}</span> akan dibuat
                    dengan shell <span class="font-mono text-white/80">{{ createUserForm.shell }}</span>.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmCreateUser = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitCreateUser"
                    >
                        Buat pengguna
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmCreateGroup"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmCreateGroup = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Buat grup?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Grup <span class="font-mono text-white/80">{{ createGroupForm.name }}</span> akan dibuat.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmCreateGroup = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="submitCreateGroup"
                    >
                        Buat grup
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="passwordTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="passwordTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Ganti password</h2>
                <p class="mt-1 text-sm text-white/50">
                    untuk <span class="font-mono text-white/80">{{ passwordTarget.username }}</span> — ini password
                    sistem user (SSH/FTP), bukan password login panel.
                </p>
                <form class="mt-5 space-y-4" @submit.prevent="submitPassword">
                    <div v-if="needsCurrentPassword(passwordTarget)">
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="modal-current-password"
                        >
                            Password panel Anda
                        </label>
                        <input
                            id="modal-current-password"
                            v-model="passwordForm.current_password"
                            type="password"
                            autocomplete="current-password"
                            class="glass-input"
                        />
                        <p class="mt-1.5 text-xs text-white/40">
                            Wajib untuk mengubah password sistem root/akun sendiri.
                        </p>
                        <p v-if="passwordForm.errors.current_password" class="mt-1.5 text-xs text-rose-300">
                            {{ passwordForm.errors.current_password }}
                        </p>
                    </div>
                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="modal-password"
                        >
                            Password baru
                        </label>
                        <input
                            id="modal-password"
                            v-model="passwordForm.password"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input"
                        />
                        <p v-if="passwordForm.errors.password" class="mt-1.5 text-xs text-rose-300">
                            {{ passwordForm.errors.password }}
                        </p>
                    </div>
                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="modal-confirmation"
                        >
                            Konfirmasi
                        </label>
                        <input
                            id="modal-confirmation"
                            v-model="passwordForm.password_confirmation"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input"
                        />
                        <p v-if="passwordForm.errors.password_confirmation" class="mt-1.5 text-xs text-rose-300">
                            {{ passwordForm.errors.password_confirmation }}
                        </p>
                    </div>
                    <div class="flex justify-end gap-2 pt-1">
                        <button
                            type="button"
                            class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="passwordTarget = null"
                        >
                            Batal
                        </button>
                        <button
                            type="submit"
                            :disabled="passwordForm.processing"
                            class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Simpan password
                        </button>
                    </div>
                </form>
            </section>
        </div>

        <div
            v-if="deleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus pengguna?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Pengguna <span class="font-mono text-white/80">{{ deleteTarget.username }}</span> akan dihapus dari
                    server. Tindakan ini tidak dapat dibatalkan.
                </p>
                <label
                    class="mt-4 flex cursor-pointer items-center gap-2 rounded-2xl border border-rose-400/20 bg-rose-400/5 p-3 text-xs text-rose-200"
                >
                    <input v-model="deleteHome" type="checkbox" class="h-4 w-4 glass-check" />
                    Hapus juga direktori home {{ deleteTarget.home }}
                </label>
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
                        @click="submitDeleteUser"
                    >
                        Hapus pengguna
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="deleteGroupTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="deleteGroupTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus grup?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Grup <span class="font-mono text-white/80">{{ deleteGroupTarget.name }}</span> akan dihapus dari
                    server.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="deleteGroupTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDeleteGroup"
                    >
                        Hapus grup
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
