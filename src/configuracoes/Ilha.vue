<script setup lang="ts">
import { config, mudar } from "../config";
import Linha from "./Linha.vue";
</script>

<template>
  <h2>Ilha</h2>
  <Linha chave nome="Esconder sozinha" sobre="Volta quando o mouse encosta no topo da tela, no meio." :ligada="config.ilha.retratil" @trocar="(retratil) => mudar({ ilha: { retratil } })" />
  <Linha chave nome="Avisar quando a música trocar" sobre="Mostra o nome da nova música por 4 segundos." :ligada="config.ilha.avisarTroca" @trocar="(avisarTroca) => mudar({ ilha: { avisarTroca } })" />
  <Linha chave nome="Mostrar o volume" sobre="As teclas de volume passam a mudar o som por aqui, e o balão do Windows não aparece." :ligada="config.ilha.volume" @trocar="(volume) => mudar({ ilha: { volume } })" />
  <Linha chave nome="Acompanhar as cópias" sobre="Com o Acervo fechado ou atrás de outra janela, mostra quanto falta e avisa quando termina." :ligada="config.ilha.copias" @trocar="(copias) => mudar({ ilha: { copias } })" />
</template>
