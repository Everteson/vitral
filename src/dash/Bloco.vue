<script setup lang="ts">
// Controle alto, de arrastar: enche de baixo para cima.
import { ref } from "vue";
import Icone, { type NomeIcone } from "../Icone.vue";

const props = defineProps<{ valor: number; nome: string; icone: NomeIcone }>();
const emit = defineEmits<{ mudar: [valor: number]; tocar: [] }>();
const caixa = ref<HTMLElement>();
const limitar = (v: number) => Math.min(1, Math.max(0, v));
function arrastar(e: PointerEvent) {
  if (!caixa.value || !e.buttons) return;
  if (e.type === "pointerdown") caixa.value.setPointerCapture(e.pointerId);
  const r = caixa.value.getBoundingClientRect();
  emit("mudar", Math.round(limitar(1 - (e.clientY - r.top) / r.height) * 100) / 100);
}
function tecla(e: KeyboardEvent) {
  const passo = { ArrowUp: 0.05, ArrowRight: 0.05, ArrowDown: -0.05, ArrowLeft: -0.05 }[e.key];
  if (passo) { e.preventDefault(); emit("mudar", limitar(props.valor + passo)); }
}
</script>

<template>
  <div ref="caixa" class="bloco" role="slider" tabindex="0" :aria-label="nome" :title="nome" :aria-valuenow="Math.round(valor * 100)" aria-valuemin="0" aria-valuemax="100" :style="{ '--v': valor }" @pointerdown="arrastar" @pointermove="arrastar" @wheel.prevent="$emit('mudar', limitar(valor - Math.sign($event.deltaY) * 0.02))" @keydown="tecla">
    <span :class="{ dentro: valor > 0.88 }">{{ Math.round(valor * 100) }}</span>
    <i :class="{ dentro: valor > 0.12 }"><Icone :nome="icone" :tamanho="18" /></i>
  </div>
</template>

<style>
.bloco { position: relative; flex: 1; overflow: hidden; border-radius: var(--raio-campo); background: var(--botao); cursor: ns-resize; touch-action: none }
.bloco::before { content: ""; position: absolute; inset: 0; background: var(--ligado); transform: scaleY(var(--v)); transform-origin: bottom }
.bloco :is(span, i) { position: absolute; left: 0; right: 0; display: grid; place-items: center; pointer-events: none }
.bloco span { top: 10px; font-size: var(--letra-2); font-variant-numeric: tabular-nums }
.bloco i { bottom: 12px }
.bloco .dentro { color: var(--no-ligado); text-shadow: none }
.bloco:focus-visible { outline: 2px solid var(--ligado); outline-offset: 2px }
</style>
