<script setup lang="ts">
// Ícone de um app ou arquivo. Só pede ao Windows quando chega perto de aparecer, porque a lista tem centenas.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "./Icone.vue";
import ImagemApp from "./ImagemApp.vue";
import { icones, pedirIcone } from "./icones";

const props = withDefaults(defineProps<{ id: string; tamanho?: number }>(), { tamanho: 32 });
const lugar = ref<HTMLElement>();
let olho: IntersectionObserver | undefined;
onMounted(() => { olho = new IntersectionObserver(([e]) => { if (e.isIntersecting) { void pedirIcone(props.id); olho?.disconnect(); } }, { rootMargin: "200px" }); if (lugar.value) olho.observe(lugar.value); });
onBeforeUnmount(() => olho?.disconnect());
watch(() => props.id, (id) => void pedirIcone(id));
</script>

<template>
  <span ref="lugar" class="icone-de-app" :style="{ width: `${tamanho}px`, height: `${tamanho}px` }"><ImagemApp v-if="icones.get(id)" :src="icones.get(id)" :tamanho="tamanho" /><Icone v-else nome="app" :tamanho="Math.round(tamanho * 0.7)" /></span>
</template>

<style>
.icone-de-app { display: grid; flex: none; place-items: center }
</style>
