<script setup lang="ts">
import { computed, ref } from "vue";
import { config, mudar } from "../config";
import { partidaCedo, partidaLer, partidaMudar } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";

// Quem guarda isto é o Windows, então lê dele: o instalador e o Gerenciador de Tarefas também mudam.
const partida = ref(false), erro = ref("");
const lerPartida = () => partidaLer().then((l) => { partida.value = l; });
void lerPartida();
const trocarPartida = (ligar: boolean) => partidaMudar(ligar).catch((e) => { erro.value = `Não mudou: ${e}`; }).then(lerPartida);
const trocarCedo = (sim: boolean) => partidaCedo(sim).then(() => { erro.value = ""; }, (e) => { erro.value = `Não mudou: ${e}`; });

const modos = [{ id: "mostrar", nome: "Mostrar" }, { id: "ocultar", nome: "Ocultar sozinha" }, { id: "esconder", nome: "Esconder" }] as const;
const sobre = computed(() => ({
  mostrar: "Fica como o Windows deixa.",
  ocultar: "Some e volta com o mouse na beirada de baixo da tela.",
  esconder: "Some de vez. Volta sozinha se o Vitral fechar ou travar.",
})[config.value.windows.barraTarefas]);
const cheias = [{ id: "sumir", nome: "Somem" }, { id: "mouse", nome: "Vêm com o mouse" }] as const;
const sobreCheia = computed(() => ({
  sumir: "Jogo e vídeo ficam com a tela só para eles.",
  mouse: "O mouse parado na beirada chama o dock, a ilha e a barra de cima. Num jogo que esconde o mouse, eles não vêm.",
})[config.value.windows.telaCheia]);
/** Sem a barra e sem o nosso lugar para cada coisa, a pessoa fica sem. */
const falta = computed(() => {
  if (config.value.windows.barraTarefas !== "esconder") return "";
  const v = [!config.value.dock.ligado && "o dock, para abrir os apps", !config.value.topo.ligada && "a barra de cima, para rede, som e hora", !config.value.bandeja.ligada && "a bandeja, para os ícones dos apps"].filter(Boolean);
  return v.length ? `Com a barra escondida, vale ligar ${v.join("; ")}.` : "";
});
const jeitos = [{ id: "rolo", nome: "Rolo" }, { id: "grade", nome: "Lado a lado" }] as const;
</script>

<template>
  <h2>Windows</h2>
  <Linha chave nome="Iniciar com o Windows" sobre="Abre sozinho quando você entra no PC." :ligada="partida" @trocar="trocarPartida" />
  <Linha v-if="partida" chave nome="Abrir antes dos outros programas" sobre="O Windows abre os programas em fila, um por vez. Assim o Vitral chega junto com a área de trabalho." :ligada="config.windows.cedo" @trocar="trocarCedo" />
  <p v-if="erro" class="fontes">{{ erro }}</p>
  <Escolha nome="Barra de tarefas" :sobre="sobre" :valor="config.windows.barraTarefas" :opcoes="[...modos]" @trocar="(barraTarefas) => mudar({ windows: { barraTarefas } })" />
  <p v-if="falta" class="fontes">{{ falta }}</p>
  <Escolha nome="Dock e ilha em tela cheia" :sobre="sobreCheia" :valor="config.windows.telaCheia" :opcoes="[...cheias]" @trocar="(telaCheia) => mudar({ windows: { telaCheia } })" />
  <Linha chave nome="Abrir os nossos painéis pela barra" sobre="O relógio abre a agenda, e rede e som, o painel rápido." :ligada="config.windows.barra" @trocar="(barra) => mudar({ windows: { barra } })" />
  <Linha chave nome="Usar o nosso Alt + Tab" sobre="Mostra as janelas abertas ao vivo. Em tela cheia volta a ser o do Windows." :ligada="config.windows.altTab" @trocar="(altTab) => mudar({ windows: { altTab } })" />
  <Escolha v-if="config.windows.altTab" nome="Jeito do Alt + Tab" sobre="O rolo gira as janelas como uma fita de filme. Num Windows que não aceita o rolo, elas ficam lado a lado." :valor="config.windows.altTabJeito" :opcoes="[...jeitos]" @trocar="(altTabJeito) => mudar({ windows: { altTabJeito } })" />
  <Linha chave nome="Janelas que escorrem" sobre="Ao minimizar, a janela escorre até o dock, e volta de lá. No tema Pixel ela se desfaz em blocos. Desligado, fica a animação do Windows." :ligada="config.windows.liquido" @trocar="(liquido) => mudar({ windows: { liquido } })" />
  <Linha chave nome="Menu da área de trabalho no tema" sobre="O botão direito mostra as mesmas opções do Windows. Com Shift, abre o do Windows." :ligada="config.windows.menuArea" @trocar="(menuArea) => mudar({ windows: { menuArea } })" />
  <Linha chave nome="Usar Win + A, Win + N e Win + W" sobre="Painel rápido, agenda e dashboard. Em tela cheia voltam a ser do Windows." :ligada="config.windows.atalhos" @trocar="(atalhos) => mudar({ windows: { atalhos } })" />
</template>
