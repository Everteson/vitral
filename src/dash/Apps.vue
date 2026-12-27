<script setup lang="ts">
import { ref, watch } from "vue";
import { esperar } from "../cartoes";
import { config, type App } from "../config";
import Icone from "../Icone.vue";
import ImagemApp from "../ImagemApp.vue";
import { appIcone, appsSugerir, dashAbrir } from "../ponte";
import { MAXIMO } from "./padrao";

const apps = ref<(App & { icone: string | null })[]>([]);
async function carregar() {
  const lista = (config.value.dash.apps ?? (await appsSugerir().catch(() => []))).slice(0, MAXIMO);
  apps.value = await Promise.all(lista.map(async (a) => ({ ...a, icone: await appIcone(a.id).catch(() => null) })));
}
void esperar(carregar());
watch(() => JSON.stringify(config.value.dash.apps), carregar);
</script>

<template>
  <article class="apps placa" data-cartao>
    <button v-for="a in apps" :key="a.id" class="linha-dash" :title="a.nome" @click="dashAbrir('app', a.id)"><ImagemApp v-if="a.icone" :src="a.icone" :tamanho="24" /><Icone v-else nome="janelas" :tamanho="20" /><span>{{ a.nome }}</span></button>
    <p v-if="!apps.length" class="fraco">Escolha os apps nas configurações.</p>
  </article>
</template>

<style>
.apps { grid-area: apps; padding: 10px }
.apps p { padding: 6px }
.linha-dash { display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; height: 40px; padding: 0 10px; border-radius: var(--raio-campo); background: none }
.linha-dash:hover { background: var(--botao) }
.linha-dash span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
</style>
