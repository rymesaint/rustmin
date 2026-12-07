<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';

interface SslInfo {
    have_ssl: string;
    ca: string;
    cert: string;
    key: string;
    cipher: string;
    tls_version: string;
    cert_expiry: string;
}

interface Props {
    user: string;
    hostname: string;
    ssl: SslInfo;
}

defineProps<Props>();
</script>

<template>
    <Head title="SSL Database" />

    <AppLayout :user="user" :hostname="hostname" title="SSL Certificate" subtitle="MariaDB">
        <GlassCard title="SSL Certificate">
            <dl class="grid gap-3 text-sm sm:grid-cols-2">
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Status SSL</dt>
                    <dd
                        class="mt-2 font-mono text-sm font-semibold"
                        :class="ssl.have_ssl === 'YES' ? 'text-emerald-300' : 'text-amber-300'"
                    >
                        {{ ssl.have_ssl || '—' }}
                    </dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Versi TLS</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ ssl.tls_version || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Sertifikat server</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">{{ ssl.cert || '— (tidak diatur)' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Berlaku sampai</dt>
                    <dd class="mt-2 font-mono text-xs text-white/80">{{ ssl.cert_expiry || '—' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">CA</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">{{ ssl.ca || '— (tidak diatur)' }}</dd>
                </div>
                <div class="rounded-xl border border-white/[0.07] bg-white/[0.03] p-4">
                    <dt class="text-[11px] uppercase tracking-wider text-white/35">Cipher</dt>
                    <dd class="mt-2 break-all font-mono text-xs text-white/80">{{ ssl.cipher || '—' }}</dd>
                </div>
            </dl>
            <p v-if="ssl.have_ssl !== 'YES'" class="mt-4 text-xs leading-relaxed text-white/40">
                SSL MariaDB saat ini nonaktif. Untuk mengaktifkannya, atur `ssl_ca`, `ssl_cert`, dan `ssl_key` di
                konfigurasi server (modul MariaDB → 50-server.cnf, grup `[mysqld]`) lalu restart layanan MariaDB —
                lakukan di luar jam sibuk karena restart memutus koneksi aplikasi.
            </p>
        </GlassCard>
    </AppLayout>
</template>
