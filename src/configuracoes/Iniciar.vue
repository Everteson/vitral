<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { config, mudar, type App } from "../config";
import { iniciarLer } from "../ponte";
import Indice from "./Indice.vue";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";

const padrao = ref<App[]>([]);
onMounted(async () => { if (!config.value.iniciar.apps) padrao.value = (await iniciarLer().catch(() => [[]] as unknown as [App[], []]))[0]; });
const apps = computed(() => config.value.iniciar.apps ?? padrao.value);
</script>

<template>
  <h2>Iniciar</h2>
  <Linha chave nome="Usar o nosso menu Iniciar" sobre="Abre pelo dock. Desligado, o botão abre o do Windows." :ligada="config.iniciar.ligado" @trocar="(ligado) => mudar({ iniciar: { ligado } })" />
  <template v-if="config.iniciar.ligado">
    <Linha chave nome="Abrir com Win, Win + S e Win + Q" sobre="As outras combinações continuam iguais. Em tela cheia, voltam a ser do Windows." :ligada="config.iniciar.tecla" @trocar="(tecla) => mudar({ iniciar: { tecla } })" />
    <Linha chave nome="Mostrar recentes" sobre="Apps instalados há pouco e os últimos arquivos abertos." :ligada="config.iniciar.recentes" @trocar="(recentes) => mudar({ iniciar: { recentes } })" />
    <Linha chave nome="Procurar arquivos" :sobre="config.indice.ligado ? 'Nomes de arquivos e pastas, junto com os apps.' : 'Usa o índice do Windows, então só acha o que está nas pastas dele.'" :ligada="config.iniciar.arquivos" @trocar="(arquivos) => mudar({ iniciar: { arquivos } })" />
    <Linha chave nome="Responder e fazer na busca" sobre="Contas, medidas e ordens: 12% de 350, 10 km em milhas, desligar em 1h, volume 30, tema neon." :ligada="config.iniciar.fazer" @trocar="(fazer) => mudar({ iniciar: { fazer } })" />
    <Linha v-if="config.iniciar.fazer" chave nome="Converter moedas" sobre="50 dólares em reais. A cotação vem da internet, do Banco Central Europeu, só quando você procura por dinheiro." :ligada="config.iniciar.moedas" @trocar="(moedas) => mudar({ iniciar: { moedas } })" />
    <Indice />
    <ListaApps :apps="apps" :maximo="28" @mudar="(apps) => mudar({ iniciar: { apps } })" />
  </template>
</template>
