<script setup lang="ts">
// Barras que acompanham o som de verdade e também servem de barra de progresso.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ouvir } from "./ponte";
import { tema } from "./temas";

const props = defineProps<{ ativa: boolean; progresso: number; podeMover: boolean; semente: string }>();
const emit = defineEmits<{ mover: [fracao: number] }>();
const N = 40;
const caixa = ref<HTMLElement>();
const alvo = new Float32Array(N), atual = new Float32Array(N);
let quadro = 0;

/** Sem som, cada música fica com um desenho próprio e baixo, em vez de uma linha reta. */
function repouso() {
  let s = [...props.semente].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
  for (let i = 0; i < N; i++) { s = (s * 1103515245 + 12345) >>> 0; alvo[i] = 0.12 + ((s >>> 16) % 100) / 420; }
}
function desenhar() {
  let mexeu = false;
  const barras = caixa.value?.children;
  for (let i = 0; i < N && barras; i++) {
    const d = alvo[i] - atual[i];
    if (Math.abs(d) > 0.004) mexeu = true;
    atual[i] += d * (d > 0 ? 0.5 : 0.18);
    const n = tema.value.degraus, h = Math.max(0.1, atual[i]);
    (barras[i] as HTMLElement).style.transform = `scaleY(${n ? Math.ceil(h * n) / n : h.toFixed(3)})`;
  }
  quadro = mexeu ? requestAnimationFrame(desenhar) : 0;
}
const acordar = () => { if (!quadro) quadro = requestAnimationFrame(desenhar); };

onMounted(() => {
  repouso(); acordar();
  ouvir("onda", (f) => {
    if (!props.ativa) return;
    // Graves no meio e agudos nas pontas: o desenho fica cheio no centro.
    for (let i = 0; i < N; i++) { const k = Math.abs(i - (N - 1) / 2) * 2; alvo[i] = f[Math.min(N - 1, Math.floor(k))] / 255; }
    acordar();
  });
});
watch(() => [props.ativa, props.semente, tema.value], () => { if (!props.ativa) repouso(); acordar(); });
onBeforeUnmount(() => cancelAnimationFrame(quadro));

function clicar(e: MouseEvent) {
  if (!props.podeMover || !caixa.value) return;
  const r = caixa.value.getBoundingClientRect();
  emit("mover", Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)));
}
</script>

<template>
  <div ref="caixa" class="onda" :class="{ movel: podeMover }" @click="clicar">
    <i v-for="i in N" :key="i" :class="{ passou: (i - 0.5) / N <= progresso }" />
  </div>
</template>

<style>
.onda { display: flex; align-items: center; justify-content: space-between; height: 34px }
.onda.movel { cursor: pointer }
.onda i { width: 4px; height: 100%; border-radius: 2px; background: var(--apagado); transform: scaleY(0.1); transition: background 0.3s }
.onda i.passou { background: var(--texto) }
</style>
