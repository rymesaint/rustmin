<script setup lang="ts">
defineProps<{
    id?: string;
    title?: string;
}>();
</script>

<template>
    <section :id="id" class="glass-card p-5 sm:p-6">
        <header v-if="title || $slots.actions" class="mb-4 flex items-center justify-between gap-3">
            <h2 v-if="title" class="text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                {{ title }}
            </h2>
            <slot name="actions" />
        </header>
        <slot />
    </section>
</template>
