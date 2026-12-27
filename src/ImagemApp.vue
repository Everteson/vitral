<script setup lang="ts">
// O desenho de um app, nas cores dele ou nas do tema.
import { comTom } from "./tom";
const props = defineProps<{ src: string | null | undefined; tamanho: number }>();
const mostra = comTom(() => props.src);
</script>

<template><img v-if="mostra" class="icone-app" :src="mostra" alt="" :width="tamanho" :height="tamanho" draggable="false" /></template>

<style>.icone-app { display: block; flex: none; pointer-events: none }</style>
