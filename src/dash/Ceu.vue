<script setup lang="ts">
import { computed, ref } from "vue";
import { esperar } from "../cartoes";
import { descrever, iconeDoClima, lerClima, type Clima } from "../clima";
import Icone from "../Icone.vue";

const clima = ref<Clima | null>(null), erro = ref("Consultando o clima…");
void esperar(lerClima().then((c) => { clima.value = c; if (!c) erro.value = "Escolha a cidade nas configurações."; }).catch((e) => (erro.value = (e as Error).message)));
const extremos = computed(() => { const g = clima.value?.horas.map((h) => h.graus) ?? []; return g.length ? [Math.max(...g), Math.min(...g)] : null; });
const horas = computed(() => (clima.value?.horas ?? []).filter((h) => h.hora > Date.now()).filter((_, i) => i % 3 === 0).slice(0, 5));
</script>

<template>
  <article class="ceu placa" data-cartao>
    <template v-if="clima">
      <header>
        <span class="cheio"><Icone :nome="iconeDoClima(clima.codigo, clima.dia)" :tamanho="32" /></span>
        <strong>{{ clima.graus }}°</strong>
        <p><b>{{ clima.cidade }}</b><span class="fraco">{{ descrever(clima.codigo) }}</span><span v-if="extremos" class="fraco" title="Máxima e mínima das próximas 24 horas">{{ extremos[0] }}° / {{ extremos[1] }}°</span></p>
      </header>
      <ol><li v-for="h in horas" :key="h.hora"><small>{{ new Date(h.hora).getHours() }}h</small><b>{{ h.graus }}°</b></li></ol>
    </template>
    <p v-else class="fraco vazio">{{ erro }}</p>
  </article>
</template>

<style>
.ceu { grid-area: ceu; padding: 14px }
.ceu header { display: flex; align-items: center; gap: 12px }
.ceu .cheio { display: grid; place-items: center; width: 60px; height: 60px }
.ceu strong { font: var(--peso-titulo) 30px var(--fonte-titulo) }
.ceu header p { flex: 1; min-width: 0; text-align: right; line-height: 1.35 }
.ceu header :is(p b, p span) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.ceu ol { display: flex; justify-content: space-between; margin: 12px 0 0; padding: 0 4px; list-style: none }
.ceu li { display: grid; justify-items: center; gap: 2px }
.ceu li small { font-size: var(--letra-2); color: var(--texto-2) }
.ceu li b { font-weight: 500 }
.ceu .vazio { display: grid; place-items: center; height: 100%; text-align: center }
</style>
