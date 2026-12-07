<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';

interface LocalUser {
    username: string;
    uid: number;
}

interface Props {
    user: string;
    hostname: string;
    users: LocalUser[];
    selectedUser: string;
    content: string;
    allow: string[] | null;
    deny: string[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);

const selectedUser = ref(props.selectedUser);
const content = ref(props.content);

watch([() => props.selectedUser, () => props.content], ([user, value]) => {
    selectedUser.value = user;
    content.value = value;
});

const regularUsers = computed(() => props.users.filter((user) => user.uid >= 1000));

const userOptions = computed(() => [
    { value: 'root', label: 'root' },
    ...regularUsers.value.map((user) => ({ value: user.username, label: user.username })),
]);

const regularUserOptions = computed(() =>
    regularUsers.value.map((user) => ({ value: user.username, label: user.username })),
);

function selectUser(username: string) {
    router.get('/cron', { user: username }, { preserveState: true, preserveScroll: true });
}

const simple = ref({
    preset: 'daily',
    minute: '0',
    hour: '2',
    day: '*',
    month: '*',
    weekday: '*',
    command: '',
});

const presets: Record<string, { minute: string; hour: string; day: string; month: string; weekday: string }> = {
    minute: { minute: '*', hour: '*', day: '*', month: '*', weekday: '*' },
    hourly: { minute: '0', hour: '*', day: '*', month: '*', weekday: '*' },
    daily: { minute: '0', hour: '2', day: '*', month: '*', weekday: '*' },
    weekly: { minute: '0', hour: '2', day: '*', month: '*', weekday: '1' },
    monthly: { minute: '0', hour: '2', day: '1', month: '*', weekday: '*' },
};

watch(
    () => simple.value.preset,
    (preset) => {
        Object.assign(simple.value, presets[preset]);
    },
);

function appendSimple() {
    const cmd = simple.value.command.trim();
    if (!cmd) {
        return;
    }

    const line = `${simple.value.minute} ${simple.value.hour} ${simple.value.day} ${simple.value.month} ${simple.value.weekday} ${cmd}`;
    content.value = content.value.trim() ? `${content.value.trimEnd()}\n${line}\n` : `${line}\n`;
    simple.value.command = '';
}

const confirmSave = ref(false);
const confirmRemove = ref(false);
const saving = ref(false);

function save() {
    saving.value = true;
    router.post(
        '/cron/install',
        { username: selectedUser.value, content: content.value },
        {
            preserveScroll: true,
            onFinish: () => {
                saving.value = false;
                confirmSave.value = false;
            },
        },
    );
}

function remove() {
    router.post(
        '/cron/remove',
        { username: selectedUser.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                confirmRemove.value = false;
                content.value = '';
            },
        },
    );
}

const accessUser = ref('');
const accessKind = ref<'allow' | 'deny'>('allow');

function accessAdd() {
    if (!accessUser.value) {
        return;
    }
    if (
        !window.confirm(
            accessKind.value === 'allow'
                ? `Izinkan ${accessUser.value} menjalankan cron?\nJika cron.allow ada, hanya pengguna terdaftar yang boleh.`
                : `Tolak ${accessUser.value} dari cron (masukkan ke cron.deny)?`,
        )
    ) {
        return;
    }

    router.post('/cron/access/add', { kind: accessKind.value, username: accessUser.value }, { preserveScroll: true });
}

function accessRemove(kind: 'allow' | 'deny', username: string) {
    if (!window.confirm(`Hapus ${username} dari cron.${kind}?`)) {
        return;
    }

    router.post('/cron/access/remove', { kind, username }, { preserveScroll: true });
}
</script>

<template>
    <Head title="Scheduled Cron Jobs" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Scheduled Cron Jobs" subtitle="Cron">
        <GlassCard title="Crontab pengguna">
            <template #actions>
                <span class="text-xs text-white/30">Perubahan memerlukan konfirmasi</span>
            </template>

            <div class="mb-4 flex flex-wrap items-end gap-3">
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Pengguna</span>
                    <SearchableSelect
                        :model-value="selectedUser"
                        :options="userOptions"
                        class="w-56"
                        @update:model-value="selectUser"
                    />
                </label>
                <button
                    type="button"
                    class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs font-medium text-rose-300 transition hover:bg-rose-400/20"
                    @click="confirmRemove = true"
                >
                    Hapus crontab
                </button>
            </div>

            <textarea
                v-model="content"
                rows="10"
                spellcheck="false"
                placeholder="# menit jam hari bulan hari-minggu perintah"
                class="glass-editor resize-y"
            />

            <div class="mt-4 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4">
                <p class="text-xs font-semibold uppercase tracking-wider text-white/50">Tambah jadwal sederhana</p>
                <div class="mt-3 grid gap-3 sm:grid-cols-2 xl:grid-cols-6">
                    <select v-model="simple.preset" class="glass-input text-xs [&>option]:text-black">
                        <option value="minute">Setiap menit</option>
                        <option value="hourly">Setiap jam</option>
                        <option value="daily">Harian</option>
                        <option value="weekly">Mingguan</option>
                        <option value="monthly">Bulanan</option>
                    </select>
                    <input v-model="simple.minute" placeholder="Menit" class="glass-input font-mono text-xs" />
                    <input v-model="simple.hour" placeholder="Jam" class="glass-input font-mono text-xs" />
                    <input v-model="simple.day" placeholder="Tanggal" class="glass-input font-mono text-xs" />
                    <input v-model="simple.month" placeholder="Bulan" class="glass-input font-mono text-xs" />
                    <input v-model="simple.weekday" placeholder="Hari" class="glass-input font-mono text-xs" />
                </div>
                <div class="mt-3 flex flex-col gap-2 sm:flex-row">
                    <input
                        v-model="simple.command"
                        placeholder="Perintah, misalnya /usr/local/bin/backup.sh"
                        class="glass-input flex-1 font-mono text-xs"
                        @keyup.enter="appendSimple"
                    />
                    <button
                        type="button"
                        class="shrink-0 rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="appendSimple"
                    >
                        Tambahkan baris
                    </button>
                </div>
            </div>

            <div class="mt-4 flex justify-end">
                <button
                    type="button"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    @click="confirmSave = true"
                >
                    Simpan crontab
                </button>
            </div>
        </GlassCard>

        <GlassCard title="Kontrol akses cron">
            <div class="grid gap-4 md:grid-cols-2">
                <div class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <p class="text-xs font-semibold uppercase tracking-wider text-white/50">cron.allow</p>
                    <p v-if="allow === null" class="mt-2 text-xs text-white/40">
                        Tidak diatur — semua pengguna boleh kecuali yang ada di cron.deny.
                    </p>
                    <div v-else class="mt-3 flex flex-wrap gap-1.5">
                        <span
                            v-for="name in allow"
                            :key="name"
                            class="inline-flex items-center gap-1.5 rounded-md border border-white/10 bg-white/5 px-2 py-1 font-mono text-[11px] text-white/70"
                        >
                            {{ name }}
                            <button
                                type="button"
                                class="text-rose-300 hover:text-rose-200"
                                @click="accessRemove('allow', name)"
                            >
                                ×
                            </button>
                        </span>
                        <span v-if="allow.length === 0" class="text-xs text-white/30"
                            >(kosong — tidak ada pengguna biasa yang boleh)</span
                        >
                    </div>
                </div>

                <div class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <p class="text-xs font-semibold uppercase tracking-wider text-white/50">cron.deny</p>
                    <div class="mt-3 flex flex-wrap gap-1.5">
                        <span
                            v-for="name in deny"
                            :key="name"
                            class="inline-flex items-center gap-1.5 rounded-md border border-rose-400/20 bg-rose-400/10 px-2 py-1 font-mono text-[11px] text-rose-200"
                        >
                            {{ name }}
                            <button
                                type="button"
                                class="text-rose-300 hover:text-rose-100"
                                @click="accessRemove('deny', name)"
                            >
                                ×
                            </button>
                        </span>
                        <span v-if="deny.length === 0" class="text-xs text-white/30">(tidak ada)</span>
                    </div>
                </div>
            </div>

            <div class="mt-4 flex flex-col gap-2 sm:flex-row">
                <select v-model="accessKind" class="glass-input w-full text-xs [&>option]:text-black sm:w-44">
                    <option value="allow">Izinkan (allow)</option>
                    <option value="deny">Tolak (deny)</option>
                </select>
                <SearchableSelect
                    v-model="accessUser"
                    :options="regularUserOptions"
                    placeholder="Pilih pengguna…"
                    class="flex-1"
                />
                <button
                    type="button"
                    class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-40"
                    :disabled="!accessUser"
                    @click="accessAdd"
                >
                    Terapkan
                </button>
            </div>
            <p class="mt-2 text-xs text-white/30">
                Jika <span class="font-mono">cron.allow</span> ada, hanya pengguna terdaftar (dan root) yang boleh
                menjalankan cron.
            </p>
        </GlassCard>

        <div
            v-if="confirmSave"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSave = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan crontab?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Crontab untuk <span class="font-mono text-white/80">{{ selectedUser }}</span> akan diganti dengan
                    isi editor saat ini. Bidang kosong akan menghapus crontab.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSave = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="saving"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="save"
                    >
                        {{ saving ? 'Menyimpan…' : 'Simpan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRemove"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRemove = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus crontab?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Semua jadwal untuk <span class="font-mono text-white/80">{{ selectedUser }}</span> akan dihapus.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRemove = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="remove"
                    >
                        Hapus crontab
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
