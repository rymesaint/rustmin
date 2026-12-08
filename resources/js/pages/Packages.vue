<script setup lang="ts">
import { router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface PackageUpdate {
    name: string;
    current: string;
    candidate: string;
    suite: string;
    security: boolean;
}

interface UpdateSummary {
    total: number;
    security: number;
}

interface Repository {
    line: string;
    enabled: boolean;
}

interface Schedule {
    update_lists: boolean;
    unattended: boolean;
    autoclean: string;
    update_lists_enabled: boolean;
    unattended_enabled: boolean;
}

interface Props {
    user: string;
    hostname: string;
    packages: PackageUpdate[];
    summary: UpdateSummary;
    repositories: Repository[];
    schedule: Schedule;
    upgradeLogExists?: boolean;
}

const props = defineProps<Props>();
const page = usePage();

const search = ref('');
const filter = ref<'all' | 'security' | 'updates'>('all');
const visibleCount = ref(25);

const selected = ref<string[]>([]);
const showUpdateModal = ref(false);
const submittingUpdate = ref(false);
const updateRunning = ref(false);

const status = computed(() => page.props.status as string | undefined);

const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();

    return props.packages.filter((pkg) => {
        if (filter.value === 'security' && !pkg.security) {
            return false;
        }

        if (filter.value === 'updates' && pkg.security) {
            return false;
        }

        return query === '' || pkg.name.toLowerCase().includes(query) || pkg.suite.toLowerCase().includes(query);
    });
});

const visible = computed(() => filtered.value.slice(0, visibleCount.value));

watch([search, filter], () => {
    visibleCount.value = 25;
});

const addForm = useForm({ line: '' });
const scheduleForm = reactive({
    update_lists: props.schedule.update_lists,
    unattended: props.schedule.unattended,
    autoclean: props.schedule.autoclean,
});

function showMore() {
    visibleCount.value += 25;
}

const allFilteredSelected = computed(
    () => filtered.value.length > 0 && filtered.value.every((pkg) => selected.value.includes(pkg.name)),
);

const selectedPackages = computed(() => props.packages.filter((pkg) => selected.value.includes(pkg.name)));

function togglePackage(name: string, checked: boolean) {
    if (checked) {
        if (!selected.value.includes(name)) {
            selected.value.push(name);
        }
    } else {
        selected.value = selected.value.filter((item) => item !== name);
    }
}

function toggleSelectAllFiltered() {
    if (allFilteredSelected.value) {
        const names = new Set(filtered.value.map((pkg) => pkg.name));
        selected.value = selected.value.filter((item) => !names.has(item));
    } else {
        const merged = new Set(selected.value);
        for (const pkg of filtered.value) {
            merged.add(pkg.name);
        }
        selected.value = [...merged];
    }
}

function clearSelection() {
    selected.value = [];
}

const showUpgradeLog = ref(false);
const upgradeLines = ref<string[]>([]);
const upgradePre = ref<HTMLPreElement | null>(null);
let upgradeSource: EventSource | null = null;

function closeUpgradeSource() {
    if (upgradeSource) {
        upgradeSource.close();
        upgradeSource = null;
    }
}

function connectUpgradeLog() {
    closeUpgradeSource();
    upgradeLines.value = [];

    upgradeSource = new EventSource('/packages/upgrade-log');

    upgradeSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;

        if (data === '</stream>') {
            updateRunning.value = false;
            closeUpgradeSource();
            setTimeout(() => router.reload(), 800);
            return;
        }

        upgradeLines.value.push(data);

        if (upgradeLines.value.length > 1000) {
            upgradeLines.value.splice(0, upgradeLines.value.length - 1000);
        }

        nextTick(() => {
            if (upgradePre.value) {
                upgradePre.value.scrollTop = upgradePre.value.scrollHeight;
            }
        });
    });
}

function openUpgradeLog() {
    showUpgradeLog.value = true;
    connectUpgradeLog();
}

function closeUpgradeLog() {
    closeUpgradeSource();
    showUpgradeLog.value = false;
}

onUnmounted(closeUpgradeSource);

function closeUpdateModal() {
    if (!submittingUpdate.value) {
        showUpdateModal.value = false;
    }
}

function submitUpdate() {
    if (submittingUpdate.value || updateRunning.value) {
        return;
    }
    submittingUpdate.value = true;
    router.post(
        '/packages/update',
        { packages: [...selected.value] },
        {
            preserveScroll: true,
            onSuccess: () => {
                showUpdateModal.value = false;
                clearSelection();
                updateRunning.value = true;
                showUpgradeLog.value = true;
                connectUpgradeLog();
            },
            onFinish: () => {
                submittingUpdate.value = false;
            },
        },
    );
}

function toggleRepository(repo: Repository) {
    const next = !repo.enabled;
    const action = next ? 'aktifkan' : 'nonaktifkan';

    if (!window.confirm(`${capitalize(action)} repository?\n${repo.line}`)) {
        return;
    }

    router.post('/packages/repositories/toggle', { line: repo.line, enabled: next });
}

function removeRepository(repo: Repository) {
    if (!window.confirm(`Hapus repository ini?\n${repo.line}`)) {
        return;
    }

    router.post('/packages/repositories/remove', { line: repo.line });
}

function addRepository() {
    if (!window.confirm(`Tambahkan repository?\n${addForm.line}`)) {
        return;
    }

    addForm.post('/packages/repositories/add', {
        onSuccess: () => addForm.reset('line'),
    });
}

function saveSchedule() {
    router.post('/packages/schedule', { ...scheduleForm });
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}
</script>

<template>
    <AppLayout :user="props.user" :hostname="props.hostname" title="Software Package Updates" subtitle="Paket">
        <p v-if="addForm.errors.line" class="text-xs text-rose-300">{{ addForm.errors.line }}</p>

        <GlassCard title="Paket yang dapat diperbarui">
            <template #actions>
                <span class="text-xs text-white/40">
                    {{ summary.total }} tersedia · {{ summary.security }} security
                </span>
            </template>

            <div class="mb-4 flex flex-wrap items-center gap-2">
                <input
                    v-model="search"
                    type="search"
                    placeholder="Cari paket atau suite…"
                    class="w-full rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs text-white placeholder-white/25 outline-none transition focus:border-indigo-400/50 focus:bg-white/10 sm:w-64"
                />
                <div class="flex rounded-lg border border-white/10 bg-white/5 p-0.5 text-[11px]">
                    <button
                        type="button"
                        class="rounded-md px-2.5 py-1.5 transition"
                        :class="filter === 'all' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'"
                        @click="filter = 'all'"
                    >
                        Semua
                    </button>
                    <button
                        type="button"
                        class="rounded-md px-2.5 py-1.5 transition"
                        :class="
                            filter === 'security' ? 'bg-rose-400/20 text-rose-200' : 'text-white/50 hover:text-white'
                        "
                        @click="filter = 'security'"
                    >
                        Security
                    </button>
                    <button
                        type="button"
                        class="rounded-md px-2.5 py-1.5 transition"
                        :class="
                            filter === 'updates' ? 'bg-amber-400/20 text-amber-200' : 'text-white/50 hover:text-white'
                        "
                        @click="filter = 'updates'"
                    >
                        Updates
                    </button>
                </div>
                <span class="text-xs text-white/30">{{ filtered.length }} paket</span>
                <span
                    v-if="selected.length > 0"
                    class="rounded-full border border-indigo-400/25 bg-indigo-400/10 px-2.5 py-1 text-xs text-indigo-200"
                >
                    {{ selected.length }} dipilih
                </span>
                <div class="ml-auto flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        :disabled="submittingUpdate || updateRunning"
                        @click="toggleSelectAllFiltered"
                    >
                        {{ allFilteredSelected ? 'Batalkan semua' : 'Pilih semua hasil filter' }}
                    </button>
                    <button
                        type="button"
                        class="inline-flex items-center gap-2 rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-3 py-1.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-40"
                        :disabled="selected.length === 0 || submittingUpdate || updateRunning"
                        @click="showUpdateModal = true"
                    >
                        <span
                            v-if="submittingUpdate || updateRunning"
                            class="inline-block h-3.5 w-3.5 animate-spin rounded-full border-2 border-white/40 border-t-white"
                        ></span>
                        {{
                            updateRunning
                                ? 'Update berjalan…'
                                : submittingUpdate
                                  ? 'Memulai…'
                                  : `Update ${selected.length} paket`
                        }}
                    </button>
                    <button
                        v-if="upgradeLogExists"
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="openUpgradeLog"
                    >
                        Lihat progres update
                    </button>
                </div>
            </div>

            <div class="overflow-x-auto">
                <table class="w-full min-w-[640px] text-left text-xs">
                    <thead>
                        <tr class="border-b border-white/10 text-white/35">
                            <th class="w-10 px-2 py-2">
                                <input
                                    type="checkbox"
                                    class="h-4 w-4 glass-check"
                                    :disabled="submittingUpdate || updateRunning"
                                    :checked="allFilteredSelected"
                                    :title="
                                        allFilteredSelected
                                            ? 'Batalkan pilihan semua hasil filter'
                                            : 'Pilih semua hasil filter'
                                    "
                                    @change="toggleSelectAllFiltered"
                                />
                            </th>
                            <th class="px-2 py-2 font-medium">Paket</th>
                            <th class="px-2 py-2 font-medium">Suite</th>
                            <th class="px-2 py-2 font-medium">Terpasang</th>
                            <th class="px-2 py-2 font-medium">Kandidat</th>
                            <th class="px-2 py-2 font-medium">Jenis</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-white/5">
                        <tr v-for="pkg in visible" :key="pkg.name + pkg.suite" class="transition hover:bg-white/[0.03]">
                            <td class="px-2 py-2">
                                <input
                                    type="checkbox"
                                    class="h-4 w-4 glass-check"
                                    :disabled="submittingUpdate || updateRunning"
                                    :checked="selected.includes(pkg.name)"
                                    @change="togglePackage(pkg.name, ($event.target as HTMLInputElement).checked)"
                                />
                            </td>
                            <td class="px-2 py-2 font-mono text-white/70">{{ pkg.name }}</td>
                            <td class="px-2 py-2 font-mono text-white/40">{{ pkg.suite }}</td>
                            <td class="px-2 py-2 font-mono text-white/40">{{ pkg.current || '—' }}</td>
                            <td class="px-2 py-2 font-mono text-white/70">{{ pkg.candidate }}</td>
                            <td class="px-2 py-2">
                                <span
                                    class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                                    :class="
                                        pkg.security
                                            ? 'border border-rose-400/25 bg-rose-400/10 text-rose-300'
                                            : 'border border-amber-400/25 bg-amber-400/10 text-amber-300'
                                    "
                                >
                                    {{ pkg.security ? 'security' : 'updates' }}
                                </span>
                            </td>
                        </tr>
                        <tr v-if="filtered.length === 0">
                            <td colspan="6" class="px-2 py-6 text-center text-white/30">Tidak ada paket yang cocok.</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div v-if="filtered.length > visible.length" class="mt-4 flex items-center gap-3">
                <button
                    type="button"
                    class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                    @click="showMore"
                >
                    Tampilkan lebih banyak
                </button>
                <span class="text-xs text-white/30"> {{ visible.length }} dari {{ filtered.length }} </span>
            </div>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard title="Repositories">
                <ul class="space-y-2">
                    <li
                        v-for="(repo, index) in repositories"
                        :key="repo.line + index"
                        class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-3 transition hover:border-white/20"
                    >
                        <p
                            class="break-all font-mono text-xs leading-relaxed"
                            :class="repo.enabled ? 'text-white/70' : 'text-white/30'"
                        >
                            {{ repo.line }}
                        </p>
                        <div class="mt-2.5 flex flex-wrap items-center gap-1.5">
                            <span
                                class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
                                :class="
                                    repo.enabled
                                        ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                        : 'border border-white/15 bg-white/5 text-white/40'
                                "
                            >
                                {{ repo.enabled ? 'enabled' : 'disabled' }}
                            </span>
                            <button
                                type="button"
                                class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                                @click="toggleRepository(repo)"
                            >
                                {{ repo.enabled ? 'Disable' : 'Enable' }}
                            </button>
                            <button
                                type="button"
                                class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                @click="removeRepository(repo)"
                            >
                                Hapus
                            </button>
                        </div>
                    </li>
                    <li v-if="repositories.length === 0" class="py-3 text-sm text-white/30">
                        Tidak ada repository yang terbaca.
                    </li>
                </ul>

                <form class="mt-4 flex flex-col gap-2 sm:flex-row" @submit.prevent="addRepository">
                    <input
                        v-model="addForm.line"
                        type="text"
                        required
                        placeholder="deb http://archive.ubuntu.com/ubuntu jammy universe"
                        class="glass-input flex-1 font-mono text-xs"
                    />
                    <button
                        type="submit"
                        :disabled="addForm.processing"
                        class="shrink-0 rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                        {{ addForm.processing ? 'Menambahkan…' : 'Tambah repository' }}
                    </button>
                </form>
                <p class="mt-2 text-xs text-white/30">
                    Repository baru disimpan ke <span class="font-mono">server-panel.list</span>. Perubahan file apt
                    memerlukan konfirmasi dan dicatat di log.
                </p>
            </GlassCard>

            <GlassCard title="Jadwal update otomatis">
                <form class="space-y-4" @submit.prevent="saveSchedule">
                    <label
                        class="flex cursor-pointer items-center justify-between gap-4 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4 transition hover:border-white/20"
                    >
                        <span>
                            <span class="block text-sm font-medium text-white/80">Update package lists</span>
                            <span class="mt-0.5 block text-xs text-white/40">
                                Jalankan apt update secara berkala.
                            </span>
                        </span>
                        <input
                            v-model="scheduleForm.update_lists"
                            type="checkbox"
                            class="h-5 w-5 shrink-0 glass-check"
                        />
                    </label>

                    <label
                        class="flex cursor-pointer items-center justify-between gap-4 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4 transition hover:border-white/20"
                    >
                        <span>
                            <span class="block text-sm font-medium text-white/80">Unattended upgrades</span>
                            <span class="mt-0.5 block text-xs text-white/40">
                                Terapkan update keamanan tanpa intervensi.
                            </span>
                        </span>
                        <input v-model="scheduleForm.unattended" type="checkbox" class="h-5 w-5 shrink-0 glass-check" />
                    </label>

                    <label class="block rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4">
                        <span class="block text-sm font-medium text-white/80">Autoclean interval (hari)</span>
                        <span class="mt-0.5 block text-xs text-white/40">
                            0 menonaktifkan pembersihan cache otomatis.
                        </span>
                        <input
                            v-model="scheduleForm.autoclean"
                            type="number"
                            min="0"
                            step="1"
                            class="glass-input mt-3 w-32 font-mono text-xs"
                        />
                    </label>

                    <button
                        type="submit"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    >
                        Simpan jadwal
                    </button>
                </form>

                <p class="mt-4 text-xs leading-relaxed text-white/30">
                    Saat ini server menjalankan update lists:
                    <span class="text-white/60">{{
                        schedule.update_lists_enabled ? (schedule.update_lists ? 'aktif' : 'nonaktif') : 'tidak diatur'
                    }}</span
                    >, unattended upgrades:
                    <span class="text-white/60">{{
                        schedule.unattended_enabled ? (schedule.unattended ? 'aktif' : 'nonaktif') : 'tidak diatur'
                    }}</span
                    >, autoclean interval: <span class="text-white/60">{{ schedule.autoclean }}</span> hari.
                </p>
            </GlassCard>
        </div>

        <div
            v-if="showUpdateModal"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="closeUpdateModal"
        >
            <section class="glass-card w-full max-w-lg p-6">
                <h2 class="text-lg font-semibold">Update {{ selected.length }} paket?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Paket berikut akan diperbarui ke versi kandidat di server. Pembaruan beberapa layanan dapat
                    menyebabkan gangguan sesaat. Proses berjalan di background.
                </p>

                <ul
                    class="mt-4 max-h-56 space-y-1 overflow-y-auto rounded-2xl border border-white/10 bg-white/[0.03] p-3 font-mono text-xs"
                >
                    <li
                        v-for="pkg in selectedPackages"
                        :key="pkg.name + pkg.suite"
                        class="flex items-center justify-between gap-3"
                    >
                        <span class="truncate text-white/70">{{ pkg.name }}</span>
                        <span class="shrink-0 text-white/35">{{ pkg.candidate }}</span>
                    </li>
                </ul>

                <div class="mt-5 flex flex-wrap justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                        :disabled="submittingUpdate"
                        @click="showUpdateModal = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="inline-flex items-center gap-2 rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                        :disabled="submittingUpdate || updateRunning"
                        @click="submitUpdate"
                    >
                        <span
                            v-if="submittingUpdate"
                            class="inline-block h-3.5 w-3.5 animate-spin rounded-full border-2 border-white/40 border-t-white"
                        ></span>
                        {{ submittingUpdate ? 'Memulai…' : updateRunning ? 'Update berjalan…' : 'Mulai update' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="showUpgradeLog"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="closeUpgradeLog"
        >
            <section class="glass-card flex max-h-[85vh] w-full max-w-2xl flex-col p-6">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">Progres update paket</h2>
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white/60 transition hover:text-white"
                        @click="closeUpgradeLog"
                    >
                        Tutup
                    </button>
                </div>
                <p class="mt-1 text-xs text-white/40">Output apt langsung…</p>
                <pre
                    ref="upgradePre"
                    class="glass-scroll mt-3 min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-white/10 bg-black/30 p-4 font-mono text-[11px] leading-relaxed text-white/70"
                    >{{ upgradeLines.join('\n') || 'Menunggu output…' }}</pre>
            </section>
        </div>
    </AppLayout>
</template>
