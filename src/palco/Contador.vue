<script setup lang="ts">
// O contador no canto do jogo. Só escuta: quem mede é o lado do Windows, uma vez por segundo.
import { onMounted, ref } from "vue";
import { contadorPronto, ouvir, type Medidas } from "../ponte";
import { linhaDeMedidas } from "./itens";
const m = ref<Medidas>();
onMounted(async () => { document.documentElement.classList.add("do-contador"); ouvir("contador", (x) => (m.value = x)); await contadorPronto(); });
</script>

<template><div v-if="m" class="contador"><span v-for="[nome, valor] in linhaDeMedidas(m)" :key="nome"><b>{{ valor }}</b> {{ nome }}</span></div></template>

<style>
.do-contador, .do-contador body { background: none; overflow: hidden }
.contador { display: inline-flex; gap: 12px; padding: 4px 10px; border-radius: 8px; background: #05080cb8; color: #c9d4de; font: 500 13px/1.5 var(--fonte); font-variant-numeric: tabular-nums; white-space: nowrap }
.contador b { color: #fff; font-weight: 700 }
</style>
