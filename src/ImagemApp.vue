<script setup lang="ts">
// O desenho de um app, nas cores dele ou nas do tema.
import { comTom, emPontos } from "./tom";
const props = defineProps<{ src: string | null | undefined; tamanho: number }>();
const mostra = comTom(() => props.src, () => props.tamanho);
</script>

<template><img v-if="mostra" class="icone-app" :class="{ 'em-pontos': emPontos }" :src="mostra" alt="" :width="tamanho" :height="tamanho" draggable="false" /></template>

<style>.icone-app { display: block; flex: none; pointer-events: none }
.icone-app.em-pontos { image-rendering: pixelated }</style>
