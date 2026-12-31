<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { descrever, iconeDoClima, lerClima, type Clima } from "../clima";
import { config, type Widget } from "../config";
import Icone from "../Icone.vue";
import { bater } from "./vivo";
const props = defineProps<{ w: Widget }>();
const clima = ref<Clima | null>(null), erro = ref("Consultando o clima…"); let lido = 0;
async function ler() { if (Date.now() - lido < 14 * 60_000) return; try { clima.value = await lerClima(); lido = Date.now(); if (!clima.value) erro.value = "Escolha a cidade nas configurações."; } catch (e) { erro.value = (e as Error).message; } }
bater(ler, 60_000);
watch(() => JSON.stringify(config.value.clima), () => { lido = 0; void ler(); });
const extremos = computed(() => { const g = clima.value?.horas.map((h) => h.graus) ?? []; return g.length ? [Math.max(...g), Math.min(...g)] : null; });
const horas = computed(() => (clima.value?.horas ?? []).filter((h) => h.hora > Date.now()).filter((_, i) => i % (props.w.tam === "g" ? 2 : 3) === 0).slice(0, props.w.tam === "g" ? 7 : 5));
/** Uma linha com as temperaturas, de 0 a 1. */
const altura = (g: number) => { const v = horas.value.map((h) => h.graus), a = Math.min(...v), b = Math.max(...v); return b > a ? (g - a) / (b - a) : 0.5; };
</script>

<template>
  <div class="w-clima">
    <template v-if="clima">
      <header><Icone :nome="iconeDoClima(clima.codigo, clima.dia)" :tamanho="w.tam === 'p' ? 34 : 40" /><strong>{{ clima.graus }}°</strong><p><b>{{ clima.cidade.split(",")[0] }}</b><span>{{ descrever(clima.codigo) }}</span></p></header>
      <p v-if="w.tam === 'g'" class="mais"><span>Umidade {{ clima.umidade }}%</span><span>Vento {{ Math.round(clima.vento) }} km/h</span><span v-if="extremos">{{ extremos[0] }}° / {{ extremos[1] }}°</span></p>
      <ol v-if="w.tam !== 'p'"><li v-for="h in horas" :key="h.hora"><b>{{ h.graus }}°</b><i v-if="w.tam === 'g'"><u :style="{ height: `${18 + altura(h.graus) * 82}%` }" /></i><Icone :nome="iconeDoClima(h.codigo, h.dia)" :tamanho="16" /><small>{{ new Date(h.hora).getHours() }}h</small></li></ol>
    </template>
    <p v-else class="vazio">{{ erro }}</p>
  </div>
</template>

<style>
.w-clima { display: flex; flex-direction: column; justify-content: space-between; height: 100%; padding: 16px }
.w-clima header { display: flex; align-items: center; gap: 12px }
.w-clima strong { font: var(--peso-titulo) 40px/1 var(--fonte-titulo) }
.w-clima header p { flex: 1; min-width: 0; text-align: right; line-height: 1.35 }
.w-clima header :is(p b, p span) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.w-clima header p span { font-size: var(--letra-2); color: var(--texto-2); font-weight: 400 }
.w-clima .mais { display: flex; justify-content: space-between; font-size: var(--letra-2); color: var(--texto-2) }
.w-clima ol { display: flex; justify-content: space-between; margin: 0; padding: 0 2px; list-style: none }
.w-clima li { display: grid; justify-items: center; gap: 4px }
.w-clima li b { font-weight: 500 }
.w-clima li small { font-size: var(--letra-2); color: var(--texto-2) }
.w-clima li i { display: flex; align-items: flex-end; width: 8px; height: 104px }
.w-clima li u { display: block; width: 100%; border-radius: var(--raio-chave); background: linear-gradient(var(--ligado), var(--apagado)) }
.tam-p .w-clima header { flex-wrap: wrap; align-content: space-between; height: 100% }
.tam-p .w-clima header p { flex-basis: 100%; text-align: left }
</style>
