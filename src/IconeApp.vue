<script setup lang="ts">
// Ícone de um app ou arquivo. Só pede ao Windows quando chega perto de aparecer, porque a lista tem centenas.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "./Icone.vue";
import ImagemApp from "./ImagemApp.vue";
import { GRANDE, icones, pedirIcone } from "./icones";

const props = withDefaults(defineProps<{ id: string; tamanho?: number }>(), { tamanho: 32 });
const chave = computed(() => props.tamanho > 60 ? GRANDE + props.id : props.id);
const lugar = ref<HTMLElement>();
let olho: IntersectionObserver | undefined;
onMounted(() => { olho = new IntersectionObserver(([e]) => { if (e.isIntersecting) { void pedirIcone(chave.value); olho?.disconnect(); } }, { rootMargin: "200px" }); if (lugar.value) olho.observe(lugar.value); });
onBeforeUnmount(() => olho?.disconnect());
watch(chave, (c) => void pedirIcone(c));
</script>

<template>
  <span ref="lugar" class="icone-de-app" :style="{ width: `${tamanho}px`, height: `${tamanho}px` }"><ImagemApp v-if="icones.get(chave)" :src="icones.get(chave)" :tamanho="tamanho" /><Icone v-else nome="app" :tamanho="Math.round(tamanho * 0.7)" /></span>
</template>

<style>
.icone-de-app { display: grid; flex: none; place-items: center }
</style>
