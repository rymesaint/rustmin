<script setup lang="ts">
import { Head, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface ServiceStatus {
    name: string;
    active: boolean;
    status: string;
}

interface Props {
    user: string;
    hostname: string;
    services: ServiceStatus[];
}

const props = defineProps<Props>();
const page = usePage();

const status = computed(() => page.props.status as string | undefined);
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

type ServiceFilter = 'all' | 'active' | 'inactive';

const serviceFilter = ref<ServiceFilter>('all');
const serviceSearch = ref('');

const activeServices = computed(() => props.services.filter((service) => service.active).length);
const inactiveServices = computed(() => props.services.length - activeServices.value);

const filteredServices = computed(() => {
    const query = serviceSearch.value.trim().toLowerCase();

    return props.services.filter((service) => {
        if (serviceFilter.value === 'active' && !service.active) {
            return false;
        }

        if (serviceFilter.value === 'inactive' && service.active) {
            return false;
        }

        return query === '' || service.name.toLowerCase().includes(query);
    });
});

function serviceControl(service: ServiceStatus, action: string) {
    const webServers = ['nginx', 'apache2', 'caddy'];
    const message =
        action === 'stop' && service.name === 'nginx'
            ? `Stop layanan "nginx"? PERINGATAN: RustMin tetap berjalan di 127.0.0.1:8444, tetapi panel TIDAK bisa diakses lewat domain sampai nginx menyala lagi.`
            : action === 'stop'
              ? `Stop layanan "${service.name}"? Website dan layanan terkait mungkin berhenti merespons.`
              : action === 'start' && webServers.includes(service.name)
                ? `${capitalize(action)} layanan "${service.name}"? Panel akan memeriksa webserver lain dan port 80/443 lebih dulu — start ditolak bila bentrok.`
                : `${capitalize(action)} layanan "${service.name}"?`;

    if (!window.confirm(message)) {
        return;
    }

    router.post(`/services/${service.name}/control`, { action });
}

function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
}
</script>

<template>
    <Head title="Layanan" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Layanan" subtitle="Sistem">
        <GlassCard title="Layanan">
            <template #actions>
                <div class="ml-auto flex flex-wrap items-center justify-end gap-2">
                    <input
                        v-model="serviceSearch"
                        type="search"
                        placeholder="Cari layanan…"
                        class="w-36 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs text-white placeholder-white/25 outline-none transition focus:border-indigo-400/50 focus:bg-white/10 sm:w-44"
                    />
                    <div class="flex rounded-lg border border-white/10 bg-white/5 p-0.5 text-[11px]">
                        <button
                            type="button"
                            class="rounded-md px-2.5 py-1 transition"
                            :class="
                                serviceFilter === 'all' ? 'bg-white/15 text-white' : 'text-white/50 hover:text-white'
                            "
                            @click="serviceFilter = 'all'"
                        >
                            Semua
                        </button>
                        <button
                            type="button"
                            class="rounded-md px-2.5 py-1 transition"
                            :class="
                                serviceFilter === 'active'
                                    ? 'bg-emerald-400/20 text-emerald-200'
                                    : 'text-white/50 hover:text-white'
                            "
                            @click="serviceFilter = 'active'"
                        >
                            Aktif ({{ activeServices }})
                        </button>
                        <button
                            type="button"
                            class="rounded-md px-2.5 py-1 transition"
                            :class="
                                serviceFilter === 'inactive'
                                    ? 'bg-rose-400/20 text-rose-200'
                                    : 'text-white/50 hover:text-white'
                            "
                            @click="serviceFilter = 'inactive'"
                        >
                            Mati ({{ inactiveServices }})
                        </button>
                    </div>
                </div>
            </template>

            <ul class="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
                <li
                    v-for="service in filteredServices"
                    :key="service.name"
                    class="rounded-2xl border border-white/[0.07] bg-white/[0.03] p-3.5 transition hover:border-white/20 hover:bg-white/[0.05]"
                >
                    <div class="flex items-center justify-between gap-3">
                        <span class="flex min-w-0 items-center gap-2 text-sm text-white/80">
                            <span
                                class="h-2 w-2 shrink-0 rounded-full"
                                :class="
                                    service.active
                                        ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.7)]'
                                        : 'bg-white/20'
                                "
                            />
                            <span class="truncate font-mono">{{ service.name }}</span>
                        </span>
                        <span class="shrink-0 font-mono text-[11px] text-white/30">{{ service.status }}</span>
                    </div>
                    <div class="mt-2.5 flex flex-wrap gap-1.5 pl-4">
                        <button
                            v-if="!service.active"
                            type="button"
                            class="rounded-md border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                            @click="serviceControl(service, 'start')"
                        >
                            Start
                        </button>
                        <button
                            v-if="service.active"
                            type="button"
                            class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="serviceControl(service, 'stop')"
                        >
                            Stop
                        </button>
                        <button
                            type="button"
                            class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                            @click="serviceControl(service, 'restart')"
                        >
                            Restart
                        </button>
                        <button
                            type="button"
                            class="rounded-md border border-white/10 bg-white/5 px-2.5 py-1 text-[11px] font-medium text-white/60 transition hover:border-white/20 hover:text-white"
                            @click="serviceControl(service, 'reload')"
                        >
                            Reload
                        </button>
                    </div>
                </li>
                <li
                    v-if="filteredServices.length === 0"
                    class="px-2 py-6 text-center text-sm text-white/30 sm:col-span-2 xl:col-span-3"
                >
                    Tidak ada layanan yang cocok.
                </li>
            </ul>
        </GlassCard>
    </AppLayout>
</template>
