<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import TerminalConsole from '@/components/TerminalConsole.vue';

interface Props {
    user: string;
    hostname: string;
    cwd: string;
}

const props = defineProps<Props>();

const introLines = [
    `Terminal server — perintah dijalankan sebagai root di ${props.hostname}.`,
    'Semua perintah tercatat di audit log. Program interaktif (vim, top, htop) tidak didukung;',
    'gunakan perintah sekali-jalan. Ketik clear untuk membersihkan layar, cd untuk pindah direktori.',
];
</script>

<template>
    <Head title="Terminal" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Terminal" subtitle="Sistem">
        <GlassCard title="Terminal">
            <template #actions>
                <span
                    class="rounded-full border border-amber-400/25 bg-amber-400/10 px-2.5 py-1 text-[11px] text-amber-200"
                >
                    root · terekam di audit log
                </span>
            </template>

            <TerminalConsole
                :username="props.user || 'root'"
                :hostname="props.hostname"
                :initial-cwd="props.cwd"
                endpoint="/terminal/run"
                complete-endpoint="/terminal/complete"
                :intro-lines="introLines"
            />
        </GlassCard>
    </AppLayout>
</template>
