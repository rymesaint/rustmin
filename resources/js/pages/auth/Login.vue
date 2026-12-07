<script setup lang="ts">
import { Head, useForm } from '@inertiajs/vue3';

const form = useForm({
    username: '',
    password: '',
});

function submit() {
    form.post('/login', {
        onFinish: () => form.reset('password'),
    });
}
</script>

<template>
    <Head title="Masuk" />

    <main class="relative flex min-h-screen items-center justify-center overflow-hidden bg-[#060913] px-4 text-white">
        <div
            class="pointer-events-none absolute -left-40 -top-40 h-[28rem] w-[28rem] rounded-full bg-indigo-500/30 blur-3xl"
        />
        <div
            class="pointer-events-none absolute -bottom-48 -right-32 h-[30rem] w-[30rem] rounded-full bg-fuchsia-500/20 blur-3xl"
        />
        <div class="pointer-events-none absolute left-1/3 top-1/2 h-72 w-72 rounded-full bg-cyan-400/10 blur-3xl" />

        <section
            class="relative w-full max-w-md rounded-3xl border border-white/10 bg-white/[0.06] p-8 shadow-2xl shadow-black/50 backdrop-blur-2xl"
        >
            <div class="mb-8">
                <p class="text-xs uppercase tracking-[0.3em] text-white/40">RustMin</p>
                <h1 class="mt-2 text-3xl font-semibold tracking-tight">Server Panel</h1>
                <p class="mt-2 text-sm leading-relaxed text-white/50">Masuk dengan akun server kamu.</p>
            </div>

            <form class="space-y-5" @submit.prevent="submit">
                <div>
                    <label
                        class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        for="username"
                    >
                        Username
                    </label>
                    <input
                        id="username"
                        v-model="form.username"
                        type="text"
                        autocomplete="username"
                        autofocus
                        placeholder="root"
                        class="w-full rounded-xl border border-white/10 bg-white/5 px-4 py-3 text-sm text-white placeholder-white/25 outline-none transition focus:border-indigo-400/60 focus:bg-white/10 focus:ring-4 focus:ring-indigo-400/10"
                    />
                    <p v-if="form.errors.username" class="mt-1.5 text-xs text-rose-300">{{ form.errors.username }}</p>
                </div>

                <div>
                    <label
                        class="mb-1.5 block text-xs font-medium uppercase tracking-wider text-white/50"
                        for="password"
                    >
                        Password
                    </label>
                    <input
                        id="password"
                        v-model="form.password"
                        type="password"
                        autocomplete="current-password"
                        placeholder="••••••••"
                        class="w-full rounded-xl border border-white/10 bg-white/5 px-4 py-3 text-sm text-white placeholder-white/25 outline-none transition focus:border-indigo-400/60 focus:bg-white/10 focus:ring-4 focus:ring-indigo-400/10"
                    />
                    <p v-if="form.errors.password" class="mt-1.5 text-xs text-rose-300">{{ form.errors.password }}</p>
                </div>

                <button
                    type="submit"
                    :disabled="form.processing"
                    class="group relative w-full overflow-hidden rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-3 text-sm font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
                >
                    <span class="relative">{{ form.processing ? 'Memeriksa…' : 'Masuk' }}</span>
                </button>
            </form>
        </section>
    </main>
</template>
