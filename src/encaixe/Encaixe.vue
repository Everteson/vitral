<script setup lang="ts">
// As partes da tela, enquanto a pessoa leva uma janela com Shift. Quem mostra, esconde e diz qual está embaixo do mouse é o Rust.
import { onMounted, ref } from "vue";
import { moverVidro, ouvir } from "../ponte";
import { tema } from "../temas";
const areas = ref<[number, number, number, number][]>([]), atual = ref(0);
let antes = "";
onMounted(() => ouvir("encaixe", (e) => {
  areas.value = e.areas; atual.value = e.atual;
  const agora = JSON.stringify(e.areas);
  if (agora === antes || !e.areas.length) return;
  antes = agora;
  void moverVidro(e.areas.map(([x, y, w, h]) => ({ x, y, w, h, r: tema.value.raioPainel })), tema.value.forca, 0, tema.value.comVidro);
}));
</script>

<template>
  <div class="partes-da-tela"><section v-for="([x, y, l, a], n) in areas" :key="n" class="placa" :class="{ escolhida: n === atual }" :style="{ left: `${x}px`, top: `${y}px`, width: `${l}px`, height: `${a}px` }"><b>{{ n + 1 }}</b></section></div>
</template>

<style>
.partes-da-tela section { position: absolute; display: grid; place-items: center; border-radius: var(--raio-painel); --placa: var(--placa-media); transition: box-shadow 0.12s }
.partes-da-tela b { font-size: 34px; font-weight: 600; opacity: 0.5 }
.partes-da-tela .escolhida { box-shadow: inset 0 0 0 3px var(--ligado) }
.partes-da-tela .escolhida::before { inset: 0; border-radius: inherit; background: var(--botao-foco) }
.partes-da-tela .escolhida b { opacity: 1 }
</style>
