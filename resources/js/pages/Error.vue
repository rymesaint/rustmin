<script setup lang="ts">
defineProps<{ status?: number }>();
</script>

<template>
    <main class="relative flex min-h-screen items-center justify-center overflow-hidden bg-[#060913] px-4 text-white">
        <div class="pointer-events-none absolute -left-40 -top-40 h-96 w-96 rounded-full bg-indigo-500/25 blur-3xl" />
        <div
            class="pointer-events-none absolute -bottom-40 -right-32 h-96 w-96 rounded-full bg-fuchsia-500/20 blur-3xl"
        />

        <section
            class="relative w-full max-w-md rounded-3xl border border-white/10 bg-white/[0.06] p-8 text-center shadow-2xl shadow-black/50 backdrop-blur-2xl"
        >
            <p class="text-xs uppercase tracking-[0.3em] text-white/35">RustMin</p>
            <p class="mt-4 text-6xl font-semibold tracking-tight">{{ status ?? 'Error' }}</p>
            <p class="mt-3 text-sm text-white/50">Terjadi kesalahan saat memuat halaman.</p>
            <a
                class="mt-6 inline-block rounded-xl border border-white/10 bg-white/5 px-4 py-2 text-sm text-white/70 transition hover:border-white/20 hover:text-white"
                href="/"
            >
                Kembali ke dashboard
            </a>
        </section>
    </main>
</template>
