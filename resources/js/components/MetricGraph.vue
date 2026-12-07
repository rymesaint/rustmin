<script setup lang="ts">
import { computed } from 'vue';

const props = withDefaults(
    defineProps<{
        label: string;
        value: string;
        sub?: string;
        series: number[];
        color?: string;
    }>(),
    { sub: '', color: '#818cf8' },
);

const gradientId = computed(() => `spark-${props.label.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`);

const points = computed(() => {
    const data = props.series.slice(-60);

    if (data.length < 2) {
        return '';
    }

    const max = Math.max(100, ...data);

    return data
        .map((value, index) => {
            const x = (index / (data.length - 1)) * 100;
            const y = 32 - Math.min(value / max, 1) * 30;

            return `${x.toFixed(2)},${y.toFixed(2)}`;
        })
        .join(' ');
});

const area = computed(() => (points.value ? `0,32 ${points.value} 100,32` : ''));
</script>

<template>
    <article class="glass-card group overflow-hidden p-5">
        <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
                <p class="text-[11px] font-medium uppercase tracking-[0.18em] text-white/40">{{ label }}</p>
                <p class="mt-2 text-2xl font-semibold tracking-tight tabular-nums">{{ value }}</p>
            </div>
            <span class="relative mt-1.5 flex h-2 w-2 shrink-0">
                <span
                    class="absolute inline-flex h-full w-full animate-ping rounded-full opacity-50"
                    :style="{ background: color }"
                />
                <span class="relative inline-flex h-2 w-2 rounded-full" :style="{ background: color }" />
            </span>
        </div>

        <svg class="mt-4 h-12 w-full" viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true">
            <defs>
                <linearGradient :id="gradientId" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" :stop-color="color" stop-opacity="0.35" />
                    <stop offset="100%" :stop-color="color" stop-opacity="0" />
                </linearGradient>
            </defs>
            <polygon v-if="area" :points="area" :fill="`url(#${gradientId})`" />
            <polyline
                v-if="points"
                :points="points"
                fill="none"
                :stroke="color"
                stroke-width="1.4"
                stroke-linejoin="round"
                stroke-linecap="round"
                vector-effect="non-scaling-stroke"
            />
        </svg>

        <p class="mt-2 truncate text-xs text-white/30">{{ sub }}</p>
    </article>
</template>
