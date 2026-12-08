<script setup lang="ts">
import { Head, Link, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';

interface Props {
    user: string;
    hostname: string;
    passwordMinLength?: number;
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);

const form = useForm({
    current_password: '',
    password: '',
    password_confirmation: '',
});

function submit() {
    if (
        !window.confirm('Ubah password akun ini? Tetap masuk di sesi ini, gunakan password baru saat login berikutnya.')
    ) {
        return;
    }

    form.post('/account/password', {
        onFinish: () => form.reset('current_password', 'password', 'password_confirmation'),
    });
}
</script>

<template>
    <Head title="Ganti Password" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Ganti Password" subtitle="Akun">
        <div class="mx-auto w-full max-w-xl">
            <section class="glass-card p-6 sm:p-8">
                <p class="text-xs uppercase tracking-[0.25em] text-white/35">Akun: {{ props.user }}</p>
                <h2 class="mt-2 text-xl font-semibold">Ubah password</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/50">
                    Masukkan password saat ini, lalu password baru. Setelah berhasil, gunakan password baru saat login
                    panel berikutnya. Ini hanya mengubah password panel — password sistem/SSH akun Linux Anda tidak ikut
                    berubah.
                </p>

                <form class="mt-6 space-y-5" @submit.prevent="submit">
                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="current"
                        >
                            Password saat ini
                        </label>
                        <input
                            id="current"
                            v-model="form.current_password"
                            type="password"
                            autocomplete="current-password"
                            class="glass-input"
                        />
                        <p v-if="form.errors.current_password" class="mt-1.5 text-xs text-rose-300">
                            {{ form.errors.current_password }}
                        </p>
                    </div>

                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="newpass"
                        >
                            Password baru
                        </label>
                        <input
                            id="newpass"
                            v-model="form.password"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input"
                        />
                        <p v-if="form.errors.password" class="mt-1.5 text-xs text-rose-300">
                            {{ form.errors.password }}
                        </p>
                        <p class="mt-1.5 text-xs text-white/30">Minimal {{ props.passwordMinLength ?? 8 }} karakter.</p>
                    </div>

                    <div>
                        <label
                            class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                            for="confirm"
                        >
                            Konfirmasi password baru
                        </label>
                        <input
                            id="confirm"
                            v-model="form.password_confirmation"
                            type="password"
                            autocomplete="new-password"
                            class="glass-input"
                        />
                        <p v-if="form.errors.password_confirmation" class="mt-1.5 text-xs text-rose-300">
                            {{ form.errors.password_confirmation }}
                        </p>
                    </div>

                    <div class="flex flex-wrap items-center gap-2 pt-1">
                        <button
                            type="submit"
                            :disabled="form.processing"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-5 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                        >
                            {{ form.processing ? 'Menyimpan…' : 'Ubah password' }}
                        </button>
                        <Link
                            href="/users"
                            class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                        >
                            Kelola pengguna & grup
                        </Link>
                    </div>
                </form>
            </section>
        </div>
    </AppLayout>
</template>
