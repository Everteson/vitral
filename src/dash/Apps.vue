<script setup lang="ts">
import { ref, watch } from "vue";
import { esperar } from "../cartoes";
import { config, type App } from "../config";
import IconeApp from "../IconeApp.vue";
import { pedirIcone } from "../icones";
import { appsSugerir, dashAbrir } from "../ponte";
import { MAXIMO } from "./padrao";

const apps = ref<App[]>([]);
async function carregar() {
  const lista = (config.value.dash.apps ?? (await appsSugerir().catch(() => []))).slice(0, MAXIMO);
  await Promise.all(lista.map((a) => pedirIcone(a.id)));
  apps.value = lista;
}
void esperar(carregar());
watch(() => JSON.stringify(config.value.dash.apps), carregar);
</script>

<template>
  <article class="apps placa" data-cartao>
    <button v-for="a in apps" :key="a.id" class="linha-dash" :title="a.nome" @click="dashAbrir('app', a.id)"><IconeApp :id="a.id" :tamanho="24" /><span>{{ a.nome }}</span></button>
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
