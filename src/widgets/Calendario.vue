<script setup lang="ts">
import { computed } from "vue";
import { carregar, chave, maiuscula, notas } from "../agenda/notas";
import type { Widget } from "../config";
import { ouvir, painelAlternar } from "../ponte";
import { usarMinuto } from "./vivo";
defineProps<{ w: Widget }>();
const agora = usarMinuto(), letras = ["D", "S", "T", "Q", "Q", "S", "S"];
void carregar();
ouvir("notas", (v) => (notas.value = v));
const hoje = computed(() => chave(agora.value)), comNota = computed(() => new Set(notas.value.map((n) => n.dia)));
const semana = computed(() => maiuscula(agora.value.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", ""))), mes = computed(() => maiuscula(agora.value.toLocaleDateString("pt-BR", { month: "long" })));
const dia = (a: number, m: number, d: number) => { const x = new Date(a, m, d); return { id: chave(x), n: x.getDate(), fora: x.getMonth() !== agora.value.getMonth() }; };
const daSemana = computed(() => { const d = agora.value; return letras.map((_, i) => dia(d.getFullYear(), d.getMonth(), d.getDate() - d.getDay() + i)); });
const doMes = computed(() => { const [a, m] = hoje.value.split("-").map(Number), antes = new Date(a, m - 1, 1).getDay(), linhas = Math.ceil((antes + new Date(a, m, 0).getDate()) / 7); return Array.from({ length: linhas * 7 }, (_, i) => dia(a, m - 1, i - antes + 1)); });
</script>

<template>
  <div class="w-calendario" title="Clique duplo abre a agenda" @dblclick="painelAlternar('agenda')">
    <header><b>{{ w.tam === "g" ? `${mes} ${agora.getFullYear()}` : semana }}</b><span v-if="w.tam === 'm'">{{ agora.getDate() }} de {{ mes.toLowerCase() }}</span></header>
    <template v-if="w.tam === 'p'"><strong>{{ agora.getDate() }}</strong><footer>{{ mes }}<i v-if="comNota.has(hoje)" title="Tem nota hoje" /></footer></template>
    <div v-else class="dias"><small v-for="(l, i) in letras" :key="i">{{ l }}</small><span v-for="d in w.tam === 'g' ? doMes : daSemana" :key="d.id" :class="{ fora: d.fora && w.tam === 'g', hoje: d.id === hoje, nota: comNota.has(d.id) }">{{ d.n }}</span></div>
  </div>
</template>

<style>
.w-calendario { display: flex; flex-direction: column; height: 100%; padding: 14px 16px }
.w-calendario header { display: flex; justify-content: space-between; font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.w-calendario header span { font: 400 var(--letra-2) var(--fonte); line-height: 20px; color: var(--texto-2) }
.w-calendario > strong { flex: 1; display: grid; place-items: center start; font: var(--peso-titulo) 72px/1 var(--fonte-titulo); font-variant-numeric: tabular-nums }
.w-calendario footer { display: flex; align-items: center; gap: 8px; color: var(--texto-2) }
.w-calendario footer i { width: 6px; height: 6px; border-radius: 50%; background: var(--alerta) }
.w-calendario .dias { flex: 1; display: grid; grid-template-columns: repeat(7, 1fr); align-items: center; justify-items: center; margin-top: 6px }
.w-calendario .dias small { font-size: var(--letra-2); color: var(--texto-2) }
.w-calendario .dias span { position: relative; display: grid; place-items: center; width: 34px; height: 34px; border-radius: var(--raio-dia); font-variant-numeric: tabular-nums }
.w-calendario .fora { color: var(--apagado-texto) }
.w-calendario .hoje { background: var(--ligado); color: var(--no-ligado); text-shadow: none; font-weight: 600 }
.w-calendario .nota::after { content: ""; position: absolute; bottom: 3px; width: 4px; height: 4px; border-radius: 50%; background: var(--alerta) }
</style>
