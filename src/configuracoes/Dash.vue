<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { config, mudar, type App, type Link } from "../config";
import { arrumarUrl, linksPadrao, MAXIMO } from "../dash/padrao";
import Icone from "../Icone.vue";
import { appsSugerir } from "../ponte";
import ListaApps from "./ListaApps.vue";
import { sem, subir } from "./listas";

const sugeridos = ref<App[]>([]), nomeLink = ref(""), urlLink = ref(""), erro = ref("");
onMounted(async () => { if (!config.value.dash.apps) sugeridos.value = await appsSugerir().catch(() => []); });
const apps = computed(() => config.value.dash.apps ?? sugeridos.value);
const links = computed(() => config.value.dash.links ?? linksPadrao);

const guardarLinks = (l: Link[]) => mudar({ dash: { links: l.map(({ nome, url }) => ({ nome, url })) } });
function porLink() {
  const url = arrumarUrl(urlLink.value);
  erro.value = url ? "" : "Endereço inválido. Exemplo: github.com.";
  if (!url) return;
  void guardarLinks([...links.value, { nome: nomeLink.value.trim() || new URL(url).hostname.replace(/^www\./, ""), url }]);
  nomeLink.value = urlLink.value = "";
}
</script>

<template>
  <h2>Dashboard</h2>
  <div class="grupo"><label>Seu nome<input :value="config.dash.nome" type="text" maxlength="40" placeholder="O da conta do Windows" @change="mudar({ dash: { nome: ($event.target as HTMLInputElement).value.trim() } })" /></label></div>

  <ListaApps :apps="apps" :maximo="MAXIMO" @mudar="(apps) => mudar({ dash: { apps } })" />

  <h3>Links <small>{{ links.length }} de {{ MAXIMO }}</small></h3>
  <ul class="grupo">
    <li v-for="(l, i) in links" :key="l.url"><span :title="l.url">{{ l.nome }}</span><button :disabled="!i" :aria-label="`Subir ${l.nome}`" @click="guardarLinks(subir(links, i))"><Icone nome="cima" :tamanho="14" /></button><button :aria-label="`Tirar ${l.nome}`" @click="guardarLinks(sem(links, i))"><Icone nome="fechar" :tamanho="12" /></button></li>
    <li v-if="links.length < MAXIMO"><form @submit.prevent="porLink"><input v-model="urlLink" type="text" spellcheck="false" placeholder="Endereço" aria-label="Endereço do link" /><input v-model="nomeLink" class="curto" type="text" maxlength="30" placeholder="Nome" aria-label="Nome do link" /><button aria-label="Adicionar link"><Icone nome="mais" :tamanho="16" /></button></form></li>
  </ul>
  <p v-if="erro" class="fontes">{{ erro }}</p>
</template>

<style>
.config h3 { margin: 14px 2px 6px; font: var(--peso-titulo) var(--letra) var(--fonte) }
.config h3 small { margin-left: 4px; font-size: var(--letra-2); font-weight: 400; color: var(--texto-2) }
.grupo { margin: 0; padding: 6px; list-style: none; background: var(--campo); border-radius: var(--raio-campo) }
.grupo :is(li, label, form) { display: flex; align-items: center; gap: 4px }
.grupo li { min-height: 34px }
.grupo li > span { flex: 1; overflow: hidden; padding: 0 8px; white-space: nowrap; text-overflow: ellipsis }
.grupo li > button:not(.achado) { background: none }
.grupo li > button:hover { background: var(--botao) }
.grupo form { flex: 1 }
.grupo label { gap: 12px; padding-left: 8px }
.grupo input { flex: 1; min-width: 0; height: 34px; padding: 0 10px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: calc(var(--raio-campo) - 4px); user-select: text }
.grupo input.curto { flex: 0 0 120px }
.grupo input:focus { box-shadow: inset 0 0 0 2px var(--ligado) }
.grupo input::placeholder { color: var(--texto-2) }
.grupo .achado { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 32px; padding: 0 10px; border-radius: calc(var(--raio-campo) - 4px); background: none }
</style>
