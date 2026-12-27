<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { descrever, iconeDoClima, lerClima, type Clima } from "../clima";
import { esperar } from "../cartoes";
import Icone from "../Icone.vue";

const clima = ref<Clima | null>(null), erro = ref(""), lendo = ref(true);
let vivo = true;
async function ler() {
  try { const c = await lerClima(); if (vivo) { clima.value = c; erro.value = c ? "" : "Escolha a cidade nas configurações."; } }
  catch (e) { if (vivo) erro.value = (e as Error).message; }
  lendo.value = false;
}
void esperar(ler());
const bate = window.setInterval(ler, 15 * 60000);
onBeforeUnmount(() => { vivo = false; clearInterval(bate); });

/** De 3 em 3 horas, a partir da próxima hora cheia. */
const horas = computed(() => (clima.value?.horas ?? []).filter((h) => h.hora > Date.now()).filter((_, i) => i % 3 === 0).slice(0, 5));
const rotulo = (t: number) => `${new Date(t).getHours()}h`;
</script>

<template>
  <article class="tempo placa" data-cartao>
    <template v-if="clima">
      <header>
        <Icone :nome="iconeDoClima(clima.codigo, clima.dia)" :tamanho="32" />
        <strong>{{ clima.graus }}°</strong>
        <div><p class="lugar"><Icone nome="local" :tamanho="14" />{{ clima.cidade }}</p><p class="fraco">{{ descrever(clima.codigo) }}</p></div>
      </header>
      <ol>
        <li v-for="h in horas" :key="h.hora"><small>{{ rotulo(h.hora) }}</small><Icone :nome="iconeDoClima(h.codigo, h.dia)" :tamanho="20" /><b>{{ h.graus }}°</b></li>
      </ol>
      <p class="fraco extra"><Icone nome="gota" :tamanho="14" />{{ clima.umidade }}%<Icone nome="vento" :tamanho="14" />{{ clima.vento }} km/h</p>
    </template>
    <p v-else class="fraco vazio">{{ lendo ? "Consultando o clima…" : erro }}</p>
  </article>
</template>

<style>
.tempo { min-height: 158px; padding: 12px 16px }
.tempo header { display: flex; align-items: center; gap: 10px }
.tempo header strong { font: var(--peso-titulo) 30px/34px var(--fonte-titulo) }
.tempo header div { flex: 1; min-width: 0; text-align: right }
.tempo .lugar { display: flex; align-items: center; justify-content: flex-end; gap: 4px; white-space: nowrap }
.tempo ol { display: flex; justify-content: space-between; margin: 10px 0; padding: 0; list-style: none }
.tempo li { display: grid; justify-items: center; gap: 4px }
.tempo li small { font-size: var(--letra-2); color: var(--texto-2) }
.tempo li b { font-weight: 500 }
.tempo .extra { display: flex; align-items: center; gap: 4px }
.tempo .extra svg:nth-of-type(2) { margin-left: 10px }
.tempo .vazio { display: grid; place-items: center; min-height: 134px; text-align: center }
</style>
