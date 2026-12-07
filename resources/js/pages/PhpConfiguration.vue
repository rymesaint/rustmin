<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface PhpVersion {
    version: string;
    sapis: string[];
}

interface DirectiveDef {
    directive: string;
    label: string;
    section: string;
    kind: string;
    options: string[];
}

interface Props {
    user: string;
    hostname: string;
    versions: PhpVersion[];
    schema: DirectiveDef[];
    version: string;
    sapi: string;
    effective: Record<string, string>;
    rawContent: string;
    extensions: string[];
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

const SECTIONS = ['Limits', 'Errors', 'Misc Options'];

const values = reactive<Record<string, string>>({});
for (const def of props.schema) {
    values[def.directive] = props.effective[def.directive] ?? '';
}

function settingsFor(section: string): DirectiveDef[] {
    return props.schema.filter((def) => def.section === section);
}

function selectVersion(version: string) {
    const target = props.versions.find((item) => item.version === version);
    const sapi = target?.sapis.includes(props.sapi)
        ? props.sapi
        : (target?.sapis.find((s) => s === 'fpm') ?? target?.sapis[0] ?? 'cli');
    router.get('/php', { version, sapi }, { preserveState: true, preserveScroll: true });
}

function selectSapi(sapi: string) {
    router.get('/php', { version: props.version, sapi }, { preserveState: true, preserveScroll: true });
}

const confirmSetting = ref<DirectiveDef | null>(null);
const settingBusy = ref(false);

function submitSetting() {
    if (!confirmSetting.value) return;
    const directive = confirmSetting.value.directive;
    settingBusy.value = true;
    router.post(
        '/php/setting',
        { version: props.version, sapi: props.sapi, directive, value: values[directive] ?? '' },
        {
            preserveScroll: true,
            onFinish: () => {
                settingBusy.value = false;
                confirmSetting.value = null;
            },
        },
    );
}

// Editor mentah php.ini

const raw = ref(props.rawContent);
const confirmRaw = ref(false);
const rawBusy = ref(false);

watch(
    () => props.rawContent,
    (value) => {
        raw.value = value;
    },
);

function submitRaw() {
    rawBusy.value = true;
    router.post(
        '/php/raw-save',
        { version: props.version, sapi: props.sapi, content: raw.value },
        {
            preserveScroll: true,
            onFinish: () => {
                rawBusy.value = false;
                confirmRaw.value = false;
            },
        },
    );
}
</script>

<template>
    <Head title="PHP Configuration" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="PHP Configuration" subtitle="Sistem">
        <GlassCard title="PHP Configuration">
            <div class="flex flex-wrap items-end gap-3">
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Versi PHP</span>
                    <div class="flex gap-1.5">
                        <button
                            v-for="item in versions"
                            :key="item.version"
                            type="button"
                            class="rounded-lg border px-3 py-2 font-mono text-xs transition"
                            :class="
                                item.version === version
                                    ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                                    : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                            "
                            @click="selectVersion(item.version)"
                        >
                            {{ item.version }}
                        </button>
                    </div>
                </label>
                <label class="block">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">SAPI</span>
                    <select
                        :value="sapi"
                        class="glass-input w-36 font-mono text-xs"
                        @change="selectSapi(($event.target as HTMLSelectElement).value)"
                    >
                        <option
                            v-for="s in versions.find((v) => v.version === version)?.sapis ?? []"
                            :key="s"
                            :value="s"
                        >
                            {{ s }}
                        </option>
                    </select>
                </label>
            </div>
            <p class="mt-3 font-mono text-[11px] text-white/35">/etc/php/{{ version }}/{{ sapi }}/php.ini</p>
            <p class="mt-1 text-xs leading-relaxed text-white/40">
                Nilai saat ini dibaca dari file php.ini. Setiap perubahan divalidasi `php -c {{ version }}` dengan
                rollback otomatis bila gagal, lalu PHP-FPM dimuat ulang untuk SAPI fpm. Cadangan disimpan sebagai
                `php.ini.bak.panel-*` di samping file aslinya.
            </p>
        </GlassCard>

        <div class="grid items-start gap-4 xl:grid-cols-2">
            <GlassCard v-for="section in SECTIONS" :key="section" :title="section">
                <div class="space-y-4">
                    <div
                        v-for="def in settingsFor(section)"
                        :key="def.directive"
                        class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-4"
                    >
                        <div class="flex flex-wrap items-end justify-between gap-3">
                            <label class="min-w-0 flex-1">
                                <span class="block text-sm font-medium text-white/80">{{ def.label }}</span>
                                <span class="mt-0.5 block font-mono text-[11px] text-white/35">
                                    {{ def.directive
                                    }}<span v-if="effective[def.directive]">
                                        · saat ini: {{ effective[def.directive] }}</span
                                    >
                                </span>
                                <select
                                    v-if="def.kind === 'select'"
                                    v-model="values[def.directive]"
                                    class="glass-input mt-2 font-mono text-xs"
                                >
                                    <option v-for="option in def.options" :key="option" :value="option">
                                        {{ option }}
                                    </option>
                                </select>
                                <input
                                    v-else
                                    v-model="values[def.directive]"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input mt-2 font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="confirmSetting = def"
                            >
                                Terapkan
                            </button>
                        </div>
                    </div>
                </div>
            </GlassCard>
        </div>

        <GlassCard title="Ekstensi Aktif">
            <div class="flex flex-wrap gap-1.5">
                <span
                    v-for="ext in extensions"
                    :key="ext"
                    class="rounded-full border border-white/10 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-white/65"
                    >{{ ext }}</span
                >
                <span v-if="extensions.length === 0" class="text-xs text-white/30"
                    >Tidak ada ekstensi terdaftar untuk SAPI ini.</span
                >
            </div>
        </GlassCard>

        <GlassCard title="Edit php.ini (Mentah)">
            <textarea v-model="raw" rows="22" spellcheck="false" class="glass-editor resize-y" />
            <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                <p v-if="errors.content" class="text-xs text-rose-300">{{ errors.content }}</p>
                <p v-else class="text-xs text-white/30">
                    File divalidasi `php -c` sebelum disimpan; gagal berarti tidak ada yang berubah.
                </p>
                <button
                    type="button"
                    class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                    @click="confirmRaw = true"
                >
                    Simpan php.ini
                </button>
            </div>
        </GlassCard>

        <div
            v-if="confirmSetting"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmSetting = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Terapkan pengaturan?</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    <span class="font-mono text-white/80">{{ confirmSetting.directive }}</span> =
                    <span class="font-mono text-white/80">{{ values[confirmSetting.directive] }}</span>
                </p>
                <p class="mt-1 font-mono text-[11px] text-white/35">PHP {{ version }} · {{ sapi }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmSetting = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="settingBusy"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitSetting"
                    >
                        {{ settingBusy ? 'Menerapkan…' : 'Terapkan' }}
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmRaw"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmRaw = false"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Simpan php.ini?</h2>
                <p class="mt-2 font-mono text-xs text-white/60">/etc/php/{{ version }}/{{ sapi }}/php.ini</p>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Konten divalidasi dengan binary PHP {{ version }} sebelum disimpan; bila gagal, file asli tidak
                    berubah.
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmRaw = false"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        :disabled="rawBusy"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        @click="submitRaw"
                    >
                        {{ rawBusy ? 'Menyimpan…' : 'Simpan' }}
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
