<script setup lang="ts">
// Uma linha com a área embaixo. Nulo é buraco: o PC dormiu ou o Vitral estava fechado.
import { computed } from "vue";
const props = withDefaults(defineProps<{ valores: (number | null)[]; /** Uma segunda linha, tracejada. */ outra?: (number | null)[]; max?: number; /** Quantos cabem. Faltando, a linha começa mais para a direita. */ cabem?: number; nome: string; grade?: boolean }>(), { max: 100 });
const L = 600, A = 200;
function riscar(v: (number | null)[]) {
  const n = Math.max(2, props.cabem ?? v.length), pula = n - v.length, x = (i: number) => (((i + pula) / (n - 1)) * L).toFixed(1), y = (k: number) => (A - 1 - Math.min(1, Math.max(0, k / (props.max || 1))) * (A - 3)).toFixed(1);
  let linha = "", area = "", de = -1;
  // Um ponto sozinho entre dois buracos também aparece.
  const fechar = (ate: number) => { if (de >= 0 && de === ate) linha += "h2"; if (de >= 0) area += `L${x(ate)} ${A}L${x(de)} ${A}Z`; de = -1; };
  v.forEach((k, i) => { if (k === null) return fechar(i - 1); const p = `${de < 0 ? "M" : "L"}${x(i)} ${y(k)}`; linha += p; area += p; if (de < 0) de = i; });
  fechar(v.length - 1);
  return { linha, area };
}
const d = computed(() => riscar(props.valores)), e = computed(() => (props.outra ? riscar(props.outra) : null));
</script>

<template>
  <svg class="grafico-pulso" :class="{ grade }" :viewBox="`0 0 ${L} ${A}`" preserveAspectRatio="none" role="img" :aria-label="nome">
    <path v-if="grade" class="fios" :d="`M0 50H${L}M0 100H${L}M0 150H${L}M100 0V${A}M200 0V${A}M300 0V${A}M400 0V${A}M500 0V${A}`" />
    <path class="area" :d="d.area" /><path v-if="e" class="linha outra" :d="e.linha" /><path class="linha" :d="d.linha" />
  </svg>
</template>

<style>
.grafico-pulso { width: 100%; height: 100%; min-height: 0; color: var(--cor, var(--ligado)); overflow: hidden }
.grafico-pulso .area { opacity: 0.2 }
.grafico-pulso .linha { fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linejoin: round; vector-effect: non-scaling-stroke }
.grafico-pulso .outra { stroke-dasharray: 4 4; opacity: 0.8 }
.grafico-pulso .fios { fill: none; stroke: var(--separador); stroke-width: 1; vector-effect: non-scaling-stroke }
</style>
