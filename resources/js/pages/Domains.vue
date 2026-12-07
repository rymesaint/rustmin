<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface Props {
    user: string;
    hostname: string;
    domains: string[];
    virtualminAvailable: boolean;
}

const props = defineProps<Props>();

const search = ref('');

const filtered = computed(() => {
    const query = search.value.trim().toLowerCase();

    if (!query) {
        return props.domains;
    }

    return props.domains.filter((domain) => domain.toLowerCase().includes(query));
});
</script>

<template>
    <Head title="Domain" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Domain" subtitle="Hosting">
        <GlassCard title="Domain terdaftar">
            <template #actions>
                <div class="ml-auto flex flex-wrap items-center justify-end gap-2">
                    <input
                        v-model="search"
                        type="search"
                        placeholder="Cari domain…"
                        class="w-44 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white placeholder-white/25 outline-none transition focus:border-indigo-400/50 focus:bg-white/10 sm:w-56"
                    />
                    <span
                        class="rounded-full px-2.5 py-1 text-[11px]"
                        :class="
                            virtualminAvailable
                                ? 'border border-emerald-400/20 bg-emerald-400/10 text-emerald-300'
                                : 'border border-amber-400/20 bg-amber-400/10 text-amber-300'
                        "
                    >
                        {{ virtualminAvailable ? 'terhubung' : 'tidak tersedia' }}
                    </span>
                </div>
            </template>

            <p class="mb-4 text-xs text-white/30">{{ filtered.length }} domain</p>

            <ul class="divide-y divide-white/5">
                <li
                    v-for="domain in filtered"
                    :key="domain"
                    class="flex items-center justify-between gap-3 rounded-xl px-2 py-3 transition hover:bg-white/[0.04]"
                >
                    <span class="flex min-w-0 items-center gap-3">
                        <span
                            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-indigo-400/10 font-mono text-xs font-semibold uppercase text-indigo-300"
                        >
                            {{ domain.slice(0, 1) }}
                        </span>
                        <span class="truncate font-mono text-sm text-white/80">{{ domain }}</span>
                    </span>
                    <a
                        :href="`https://${domain}`"
                        target="_blank"
                        rel="noreferrer"
                        class="shrink-0 rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                    >
                        Buka
                    </a>
                </li>
                <li v-if="filtered.length === 0" class="px-2 py-8 text-center text-sm text-white/30">
                    Tidak ada domain yang cocok.
                </li>
            </ul>
        </GlassCard>
    </AppLayout>
</template>
