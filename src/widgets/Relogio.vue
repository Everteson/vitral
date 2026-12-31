<script setup lang="ts">
import { computed } from "vue";
import type { Widget } from "../config";
import { usarMinuto } from "./vivo";
const props = defineProps<{ w: Widget }>();
const agora = usarMinuto(), dois = (n: number) => String(n).padStart(2, "0");
const semana = computed(() => agora.value.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", "")), dia = computed(() => agora.value.toLocaleDateString("pt-BR", { day: "numeric", month: "long" }));
const ponteiros = computed(() => props.w.estilo === "ponteiros"), h = computed(() => agora.value.getHours() * 30 + agora.value.getMinutes() / 2), m = computed(() => agora.value.getMinutes() * 6);
</script>

<template>
  <div class="w-relogio" :class="{ ponteiros }">
    <svg v-if="ponteiros" viewBox="0 0 100 100" aria-hidden="true">
      <path v-for="n in 12" :key="n" :d="n % 3 ? 'M50 5v4' : 'M50 5v8'" :transform="`rotate(${n * 30} 50 50)`" class="risco" :class="{ forte: !(n % 3) }" />
      <path d="M50 52V26" class="hora" :transform="`rotate(${h} 50 50)`" /><path d="M50 54V13" class="minuto" :transform="`rotate(${m} 50 50)`" /><circle cx="50" cy="50" r="3" />
    </svg>
    <time v-else><b>{{ dois(agora.getHours()) }}</b><b>{{ dois(agora.getMinutes()) }}</b></time>
    <p v-if="w.tam !== 'p' || !ponteiros"><span>{{ semana }}</span><strong>{{ dia }}</strong></p>
  </div>
</template>

<style>
.w-relogio { display: flex; flex-direction: column; justify-content: center; align-items: center; gap: 6px; height: 100%; padding: 14px }
.w-relogio time { display: flex; font: var(--peso-titulo) 52px/1 var(--fonte-titulo); font-variant-numeric: tabular-nums }
.w-relogio time b + b { color: var(--texto-2) }
.w-relogio time b + b::before { content: ":"; margin: 0 2px; opacity: 0.6 }
.w-relogio p { text-align: center; line-height: 1.35; font-size: var(--letra-2) }
.w-relogio p span { display: block; color: var(--texto-2) }
.w-relogio p strong { font-weight: 500 }
.w-relogio svg { width: 132px; height: 132px }
.w-relogio .risco { stroke: var(--apagado-texto); stroke-width: 1.4; stroke-linecap: round }
.w-relogio .risco.forte { stroke: var(--texto); stroke-width: 2 }
.w-relogio .hora { stroke: var(--texto); stroke-width: 5; stroke-linecap: round }
.w-relogio .minuto { stroke: var(--ligado); stroke-width: 3; stroke-linecap: round }
.w-relogio circle { fill: var(--ligado) }
.tam-m .w-relogio { flex-direction: row; gap: 26px }
.tam-m .w-relogio time { font-size: 62px }
.tam-m .w-relogio:not(.ponteiros) p { text-align: left }
.tam-m .w-relogio:not(.ponteiros) { gap: 18px }
.tam-g .w-relogio { gap: 14px }
.tam-g .w-relogio time { flex-direction: column; font-size: 118px; line-height: 0.95 }
.tam-g .w-relogio time b + b::before { content: none }
.tam-g .w-relogio svg { width: 230px; height: 230px }
.w-relogio:is(.ponteiros, *) p { white-space: nowrap }
:is(.tam-m, .tam-g) .w-relogio p { font-size: var(--letra-titulo) }
</style>
