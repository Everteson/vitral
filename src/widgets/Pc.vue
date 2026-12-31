<script setup lang="ts">
import { computed, ref } from "vue";
import type { Widget } from "../config";
import { pulsoAbrir, sistemaLer, type Medida } from "../ponte";
import { bater } from "./vivo";
const props = defineProps<{ w: Widget }>();
const medidas = ref<Medida[]>([]), passado = ref<number[][]>([]), QUANTOS = 45;
bater(async () => { const m = await sistemaLer(true); medidas.value = m; if (props.w.tam === "g") passado.value = [...passado.value, m.slice(0, 2).map((x) => x.uso)].slice(-QUANTOS); }, 2000);
const aqui = computed(() => medidas.value.slice(0, props.w.tam === "p" ? 2 : 4));
const linha = (k: number) => passado.value.map((p, i) => `${i ? "L" : "M"}${((i + QUANTOS - passado.value.length) / (QUANTOS - 1)) * 100} ${38 - (p[k] ?? 0) * 36}`).join("");
const VOLTA = 2 * Math.PI * 26;
</script>

<template>
  <div class="w-pc">
    <svg v-if="w.tam === 'g'" class="passado" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true"><path d="M0 38H100M0 20H100" /><path :d="linha(1)" class="mem" /><path :d="linha(0)" class="cpu" /></svg>
    <div v-if="w.tam === 'p'" class="aneis"><figure v-for="m in aqui" :key="m.nome" role="meter" :aria-label="m.nome" :aria-valuenow="Math.round(m.uso * 100)"><svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="26" /><circle cx="32" cy="32" r="26" class="cheia" :class="{ alto: m.uso >= 0.9 }" :stroke-dasharray="`${VOLTA * m.uso} ${VOLTA}`" /></svg><b>{{ Math.round(m.uso * 100) }}</b><figcaption>{{ m.nome }}</figcaption></figure></div>
    <template v-else><div v-for="m in aqui" :key="m.nome" class="barra-pc" role="meter" :aria-label="m.nome" :aria-valuenow="Math.round(m.uso * 100)"><span>{{ m.nome }}</span><i :class="{ alto: m.uso >= 0.9 }"><b :style="{ transform: `scaleX(${m.uso.toFixed(3)})` }" /></i><small>{{ m.graus ? `${Math.round(m.graus)}° ` : "" }}{{ Math.round(m.uso * 100) }}%</small></div></template>
    <button class="abrir-pc" aria-label="Abrir o Pulso" title="Abrir o Pulso" @click="pulsoAbrir()" />
  </div>
</template>

<style>
.w-pc { position: relative; display: flex; flex-direction: column; justify-content: space-evenly; height: 100%; padding: 12px 18px }
.w-pc .abrir-pc { position: absolute; top: 0; right: 0; width: 34px; height: 34px; background: none; box-shadow: none }
.barra-pc { display: flex; align-items: center; gap: 12px }
.barra-pc span { width: 42px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.barra-pc i { flex: 1; height: 6px; overflow: hidden; border-radius: var(--raio-chave); background: var(--apagado) }
.barra-pc b { display: block; height: 100%; background: var(--ligado); transform-origin: left; transition: transform 0.5s var(--curva) }
.barra-pc .alto b { background: var(--alerta) }
.barra-pc small { min-width: 58px; text-align: right; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.w-pc .passado { width: 100%; height: 128px }
.w-pc .passado path { fill: none; stroke: var(--separador); stroke-width: 1; vector-effect: non-scaling-stroke }
.w-pc .passado .cpu { stroke: var(--ligado); stroke-width: 2 }
.w-pc .passado .mem { stroke: var(--texto-2); stroke-width: 1.5; opacity: 0.6 }
.aneis { display: flex; justify-content: space-between; margin: 0 -6px }
.aneis figure { position: relative; margin: 0; width: 64px; text-align: center }
.aneis svg { display: block; rotate: -90deg }
.aneis circle { fill: none; stroke: var(--apagado); stroke-width: 6 }
.aneis .cheia { stroke: var(--ligado); stroke-linecap: round; transition: stroke-dasharray 0.5s var(--curva) }
.aneis .alto { stroke: var(--alerta) }
.aneis b { position: absolute; inset: 0 0 auto; line-height: 64px; font: var(--peso-titulo) 17px/64px var(--fonte-titulo); font-variant-numeric: tabular-nums }
.aneis figcaption { margin-top: 6px; font-size: var(--letra-2); color: var(--texto-2) }
</style>
