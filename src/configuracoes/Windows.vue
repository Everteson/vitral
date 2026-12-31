<script setup lang="ts">
import { computed, ref } from "vue";
import { config, mudar } from "../config";
import { partidaLer, partidaMudar } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";

// Quem guarda isto é o Windows, então lê dele: o instalador e o Gerenciador de Tarefas também mudam.
const partida = ref(false), erro = ref("");
const lerPartida = () => partidaLer().then((l) => { partida.value = l; });
void lerPartida();
const trocarPartida = (ligar: boolean) => partidaMudar(ligar).catch((e) => { erro.value = `Não mudou: ${e}`; }).then(lerPartida);

const modos = [{ id: "mostrar", nome: "Mostrar" }, { id: "ocultar", nome: "Ocultar sozinha" }, { id: "esconder", nome: "Esconder" }] as const;
const sobre = computed(() => ({
  mostrar: "Fica como o Windows deixa.",
  ocultar: "Some e volta com o mouse na beirada de baixo da tela.",
  esconder: "Some de vez. Volta sozinha se o Vitral fechar ou travar.",
})[config.value.windows.barraTarefas]);
/** Sem a barra e sem o nosso lugar para cada coisa, a pessoa fica sem. */
const falta = computed(() => {
  if (config.value.windows.barraTarefas !== "esconder") return "";
  const v = [!config.value.dock.ligado && "o dock, para abrir os apps", !config.value.topo.ligada && "a barra de cima, para rede, som e hora", !config.value.bandeja.ligada && "a bandeja, para os ícones dos apps"].filter(Boolean);
  return v.length ? `Com a barra escondida, vale ligar ${v.join("; ")}.` : "";
});
</script>

<template>
  <h2>Windows</h2>
  <Linha chave nome="Iniciar com o Windows" sobre="Abre sozinho quando você entra no PC." :ligada="partida" @trocar="trocarPartida" />
  <p v-if="erro" class="fontes">{{ erro }}</p>
  <Escolha nome="Barra de tarefas" :sobre="sobre" :valor="config.windows.barraTarefas" :opcoes="[...modos]" @trocar="(barraTarefas) => mudar({ windows: { barraTarefas } })" />
  <p v-if="falta" class="fontes">{{ falta }}</p>
  <Linha chave nome="Abrir os nossos painéis pela barra" sobre="O relógio abre a agenda, e rede e som, o painel rápido." :ligada="config.windows.barra" @trocar="(barra) => mudar({ windows: { barra } })" />
  <Linha chave nome="Usar o nosso Alt + Tab" sobre="Mostra as janelas abertas ao vivo. Em tela cheia volta a ser o do Windows." :ligada="config.windows.altTab" @trocar="(altTab) => mudar({ windows: { altTab } })" />
  <Linha chave nome="Menu da área de trabalho no tema" sobre="O botão direito mostra as mesmas opções do Windows. Com Shift, abre o do Windows." :ligada="config.windows.menuArea" @trocar="(menuArea) => mudar({ windows: { menuArea } })" />
  <Linha chave nome="Usar Win + A, Win + N e Win + W" sobre="Painel rápido, agenda e dashboard. Em tela cheia voltam a ser do Windows." :ligada="config.windows.atalhos" @trocar="(atalhos) => mudar({ windows: { atalhos } })" />
</template>
