<script lang="ts" setup>
// The Rust server serves this from public/, outside the Vite bundle.
const markUrl = '/brand/mark.svg';
</script>

<template>
    <span class="inline-flex w-fit items-center gap-2 font-semibold leading-none tracking-tight">
        <img :src="markUrl" alt="" height="28" width="28" />
        <span>Margindrop</span>
    </span>
</template>
