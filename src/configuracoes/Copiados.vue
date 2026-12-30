<script setup lang="ts">
import { ref } from "vue";
import { config, mudar } from "../config";
import { copiadosLimpar } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";

const prazos = [{ id: "1", nome: "1 dia" }, { id: "7", nome: "7 dias" }, { id: "30", nome: "30 dias" }, { id: "0", nome: "Sem prazo" }];
const passo = ref<"" | "certeza" | "feito">("");
async function limpar() { if (passo.value !== "certeza") { passo.value = "certeza"; return; } await copiadosLimpar(); passo.value = "feito"; }
</script>

<template>
  <h2>Copiados</h2>
  <Linha chave nome="Guardar o que eu copiar" sobre="Textos, imagens e arquivos, com busca. Fica cifrado neste PC, e nada sai dele." :ligada="config.copiados.ligado" @trocar="(ligado) => mudar({ copiados: { ligado } })" />
  <template v-if="config.copiados.ligado">
    <Linha chave nome="Abrir com Win + V" sobre="Desligado, a tecla volta a abrir o do Windows. Em tela cheia ela também é dele." :ligada="config.copiados.tecla" @trocar="(tecla) => mudar({ copiados: { tecla } })" />
    <Linha chave nome="Guardar imagens" sobre="Prints e fotos copiadas." :ligada="config.copiados.imagens" @trocar="(imagens) => mudar({ copiados: { imagens } })" />
    <Escolha nome="Por quanto tempo" sobre="Os fixados ficam até você tirar. Ao todo cabem 500 itens, ou 400 MB." :valor="String(config.copiados.dias)" :opcoes="prazos" @trocar="(d) => mudar({ copiados: { dias: +d } })" />
    <Linha nome="Limpar o histórico" :sobre="passo === 'feito' ? 'Limpo. Os fixados ficaram.' : 'Os fixados ficam.'"><button class="com-texto" @click="limpar">{{ passo === "certeza" ? "Limpar tudo?" : "Limpar" }}</button></Linha>
    <p class="fontes">Senha copiada de um gerenciador, ou da lista de senhas do navegador, nunca é guardada. Os apps abaixo também ficam de fora.</p>
    <ListaApps :apps="config.copiados.ignorar" :maximo="20" @mudar="(ignorar) => mudar({ copiados: { ignorar } })" />
  </template>
</template>
