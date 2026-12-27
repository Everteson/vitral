<script setup lang="ts">
import { computed } from "vue";
import { config } from "../config";
import { dashAbrir } from "../ponte";
import { desenhoDoSite, linksPadrao, MAXIMO } from "./padrao";
const links = computed(() => (config.value.dash.links ?? linksPadrao).slice(0, MAXIMO).map((l) => ({ ...l, desenho: desenhoDoSite(l.url) })));
</script>

<template>
  <article class="links placa" data-cartao>
    <button v-for="l in links" :key="l.url" class="cheio" :title="l.nome" :aria-label="l.nome" @click="dashAbrir('link', l.url)"><svg v-if="l.desenho" viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path :d="l.desenho" /></svg><b v-else>{{ l.nome.charAt(0).toUpperCase() }}</b></button>
    <p v-if="!links.length" class="fraco">Escolha os links nas configurações.</p>
  </article>
</template>

<style>
.links { grid-area: links; display: flex; align-items: center; justify-content: space-between; padding: 0 16px }
.links button { width: 38px; height: 38px; border-radius: var(--raio-campo) }
.links button:hover { background: var(--ligado); scale: 1.06 }
.links b { font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
</style>
