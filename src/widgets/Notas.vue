<script setup lang="ts">
import { computed } from "vue";
import { carregar, chave, notas, quando } from "../agenda/notas";
import type { Widget } from "../config";
import Icone from "../Icone.vue";
import { ouvir, painelAlternar } from "../ponte";
import { usarMinuto } from "./vivo";
const props = defineProps<{ w: Widget }>();
const agora = usarMinuto();
void carregar();
ouvir("notas", (v) => (notas.value = v));
const todas = computed(() => { const d = agora.value, hoje = chave(d), hora = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }); return notas.value.filter((n) => n.dia > hoje || (n.dia === hoje && (!n.hora || n.hora >= hora))); });
const lista = computed(() => todas.value.slice(0, { p: 2, m: 3, g: 8 }[props.w.tam as "p"] ?? 3));
</script>

<template>
  <div class="w-notas">
    <header><h1>{{ w.tam === "p" ? "Notas" : "Próximas notas" }}</h1><button aria-label="Abrir as notas" title="Abrir as notas" @click="painelAlternar('notas')"><Icone nome="mais" :tamanho="14" /></button></header>
    <ul v-if="lista.length"><li v-for="n in lista" :key="n.id"><span :title="n.texto">{{ n.texto }}</span><small>{{ quando(n) }}</small></li></ul>
    <p v-else class="vazio">Nada marcado</p>
  </div>
</template>

<style>
.w-notas { display: flex; flex-direction: column; height: 100%; padding: 12px 14px }
.w-notas header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 4px }
.w-notas h1 { font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.w-notas header button { width: 26px; height: 26px }
.w-notas ul { margin: 0; padding: 0; list-style: none }
.w-notas li { display: flex; align-items: center; gap: 10px; height: 32px }
.w-notas li + li { border-top: 1px solid var(--separador) }
.w-notas li span { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.w-notas li small { font-size: var(--letra-2); color: var(--texto-2) }
.tam-p .w-notas li { display: block; height: auto; padding: 5px 0 }
.tam-p .w-notas li span { display: block; line-height: 1.3 }
</style>
