<script setup lang="ts">
// The Rust server serves this from public/, outside the Vite bundle.
const markUrl = '/brand/mark.svg';
</script>

<template>
    <span class="inline-flex w-fit items-center gap-2 font-semibold leading-none tracking-tight">
        <img :src="markUrl" alt="" width="28" height="28" />
        <span>Margindrop</span>
    </span>
</template>
