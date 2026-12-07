<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';

const form = useForm({
    twofactor: '',
});

function submit() {
    form.post('/login/two-factor', {
        onFinish: () => form.reset('twofactor'),
    });
}

function cancel() {
    router.post('/logout');
}
</script>

<template>
    <Head title="Verifikasi 2FA" />

    <main class="relative flex min-h-screen items-center justify-center overflow-hidden bg-[#060913] px-4 text-white">
        <div
            class="pointer-events-none absolute -left-40 -top-40 h-[28rem] w-[28rem] rounded-full bg-indigo-500/30 blur-3xl"
        />
        <div
            class="pointer-events-none absolute -bottom-48 -right-32 h-[30rem] w-[30rem] rounded-full bg-fuchsia-500/20 blur-3xl"
        />

        <section
            class="relative w-full max-w-md rounded-3xl border border-white/10 bg-white/[0.06] p-8 shadow-2xl shadow-black/50 backdrop-blur-2xl"
        >
            <p class="text-xs uppercase tracking-[0.3em] text-white/40">RustMin</p>
            <h1 class="mt-2 text-3xl font-semibold tracking-tight">Verifikasi 2FA</h1>
            <p class="mt-2 text-sm leading-relaxed text-white/50">
                Masukkan kode 6 digit dari aplikasi authenticator kamu untuk menyelesaikan login.
            </p>

            <form class="mt-8 space-y-5" @submit.prevent="submit">
                <div>
                    <label
                        class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        for="twofactor"
                    >
                        Kode 2FA
                    </label>
                    <input
                        id="twofactor"
                        v-model="form.twofactor"
                        type="text"
                        inputmode="numeric"
                        autocomplete="one-time-code"
                        autofocus
                        maxlength="6"
                        placeholder="123456"
                        class="w-full rounded-xl border border-white/10 bg-white/5 px-4 py-3 text-center text-lg tracking-[0.5em] text-white placeholder-white/25 outline-none transition focus:border-indigo-400/60 focus:bg-white/10 focus:ring-4 focus:ring-indigo-400/10"
                    />
                    <p v-if="form.errors.twofactor" class="mt-1.5 text-xs text-rose-300">{{ form.errors.twofactor }}</p>
                </div>

                <button
                    type="submit"
                    :disabled="form.processing"
                    class="w-full rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-3 text-sm font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                >
                    {{ form.processing ? 'Memeriksa…' : 'Verifikasi' }}
                </button>

                <button
                    type="button"
                    class="w-full text-center text-xs text-white/40 hover:text-white/70"
                    @click="cancel"
                >
                    Batal, kembali ke login
                </button>
            </form>
        </section>
    </main>
</template>
