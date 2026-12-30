<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { config, mudar, type App } from "../config";
import { dockFixados } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";

const padrao = ref<App[]>([]);
onMounted(async () => { if (!config.value.dock.apps) padrao.value = await dockFixados().catch(() => []); });
const apps = computed(() => config.value.dock.apps ?? padrao.value);

const modos = [{ id: "desviar", nome: "Desviar" }, { id: "ocultar", nome: "Ocultar sozinho" }, { id: "fixo", nome: "Fixo" }] as const;
const sobreModo = computed(() => ({
  desviar: "Fica à vista até uma janela passar por cima dele. Volta com o mouse na beirada da tela.",
  ocultar: "Só aparece com o mouse na beirada da tela.",
  fixo: "Fica por cima dos apps, mesmo maximizados. Em jogo ou vídeo de tela cheia ele some.",
})[config.value.dock.modo]);
const lados = [{ id: "esquerda", nome: "Esquerda" }, { id: "baixo", nome: "Embaixo" }, { id: "direita", nome: "Direita" }] as const;
const posicoes = computed(() => {
  const [a, b] = config.value.dock.lado === "baixo" ? ["Esquerda", "Direita"] : ["Em cima", "Embaixo"];
  return [{ id: "inicio" as const, nome: a }, { id: "centro" as const, nome: "Centro" }, { id: "fim" as const, nome: b }];
});
</script>

<template>
  <h2>Dock</h2>
  <Linha chave nome="Mostrar o dock" sobre="Iniciar, busca e os teus apps. Para pôr mais um, arraste o ícone da área de trabalho até ele." :ligada="config.dock.ligado" @trocar="(ligado) => mudar({ dock: { ligado } })" />
  <template v-if="config.dock.ligado">
    <Escolha nome="Quando aparece" :sobre="sobreModo" :valor="config.dock.modo" :opcoes="[...modos]" @trocar="(modo) => mudar({ dock: { modo } })" />
    <Linha v-if="config.dock.modo === 'fixo'" chave nome="Não cobrir as janelas" sobre="A janela maximizada termina antes do dock." :ligada="config.dock.reservar" @trocar="(reservar) => mudar({ dock: { reservar } })" />
    <Linha chave nome="Em todas as telas" sobre="Cada tela ganha o seu, com os mesmos apps. A bandeja e o relógio ficam só na principal." :ligada="config.dock.todas" @trocar="(todas) => mudar({ dock: { todas } })" />
    <Linha chave nome="Prévia das janelas" sobre="O mouse em cima de um app mostra as janelas dele ao vivo. Clique abre, e o botão do meio fecha." :ligada="config.dock.previa" @trocar="(previa) => mudar({ dock: { previa } })" />
    <Escolha nome="Lado da tela" :valor="config.dock.lado" :opcoes="[...lados]" @trocar="(lado) => mudar({ dock: { lado } })" />
    <Escolha nome="Posição nesse lado" :valor="config.dock.alinhar" :opcoes="posicoes" @trocar="(alinhar) => mudar({ dock: { alinhar } })" />
    <ListaApps :apps="apps" :maximo="16" @mudar="(apps) => mudar({ dock: { apps } })" />
  </template>
</template>
