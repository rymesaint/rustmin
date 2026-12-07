<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

export interface SelectOption {
    value: string;
    label: string;
}

const model = defineModel<string>({ required: true });

const props = withDefaults(
    defineProps<{
        options: SelectOption[];
        placeholder?: string;
    }>(),
    { placeholder: 'Pilih…' },
);

const open = ref(false);
const openUp = ref(false);
const query = ref('');
const root = ref<HTMLElement | null>(null);
const input = ref<HTMLInputElement | null>(null);

const selectedLabel = computed(() => props.options.find((option) => option.value === model.value)?.label ?? '');

const filtered = computed(() => {
    const keyword = query.value.trim().toLowerCase();

    if (!keyword) {
        return props.options;
    }

    return props.options.filter(
        (option) => option.label.toLowerCase().includes(keyword) || option.value.toLowerCase().includes(keyword),
    );
});

watch(open, (isOpen) => {
    if (isOpen) {
        query.value = '';
        nextTick(() => input.value?.focus());
    }
});

function toggle() {
    if (!open.value && root.value) {
        const rect = root.value.getBoundingClientRect();
        // Search box (~52px) + list (max-h-56) + borders/padding.
        const estimatedHeight = 300;
        openUp.value = window.innerHeight - rect.bottom < estimatedHeight;
    }

    open.value = !open.value;
}

function select(option: SelectOption) {
    model.value = option.value;
    open.value = false;
}

function onDocumentClick(event: MouseEvent) {
    if (root.value && !root.value.contains(event.target as Node)) {
        open.value = false;
    }
}

onMounted(() => document.addEventListener('click', onDocumentClick));
onBeforeUnmount(() => document.removeEventListener('click', onDocumentClick));
</script>

<template>
    <div ref="root" class="relative">
        <button
            type="button"
            class="glass-input flex w-full items-center justify-between gap-2 text-left"
            :aria-expanded="open"
            @click="toggle"
            @keydown.escape="open = false"
        >
            <span class="truncate" :class="selectedLabel ? '' : 'text-white/25'">{{
                selectedLabel || placeholder
            }}</span>
            <svg
                class="h-4 w-4 shrink-0 text-white/40 transition-transform duration-200"
                :class="open ? 'rotate-180' : ''"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
            >
                <path d="m6 9 6 6 6-6" />
            </svg>
        </button>

        <div
            v-if="open"
            class="absolute left-0 right-0 z-40 overflow-hidden rounded-2xl border border-white/10 bg-[#0d1222]/95 shadow-2xl shadow-black/60 backdrop-blur-2xl"
            :class="openUp ? 'bottom-full mb-2' : 'top-full mt-2'"
        >
            <div class="border-b border-white/10 p-2">
                <input
                    ref="input"
                    v-model="query"
                    type="search"
                    placeholder="Cari…"
                    class="glass-input"
                    @keydown.escape="open = false"
                />
            </div>
            <ul class="glass-scroll max-h-56 overflow-y-auto p-1.5">
                <li v-for="option in filtered" :key="option.value + '|' + option.label">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between gap-2 rounded-lg px-3 py-2 text-left text-xs transition hover:bg-white/10"
                        :class="option.value === model ? 'bg-white/10 text-white' : 'text-white/60'"
                        @click="select(option)"
                    >
                        <span class="truncate font-mono">{{ option.label }}</span>
                        <svg
                            v-if="option.value === model"
                            class="h-3.5 w-3.5 shrink-0 text-indigo-300"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2.5"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            aria-hidden="true"
                        >
                            <path d="M20 6 9 17l-5-5" />
                        </svg>
                    </button>
                </li>
                <li v-if="filtered.length === 0" class="px-3 py-4 text-center text-xs text-white/30">
                    Tidak ada pilihan yang cocok.
                </li>
            </ul>
        </div>
    </div>
</template>
