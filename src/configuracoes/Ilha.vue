<script setup lang="ts">
import { config, mudar } from "../config";
import Linha from "./Linha.vue";
</script>

<template>
  <h2>Ilha</h2>
  <Linha chave nome="Esconder sozinha" sobre="Volta quando o mouse encosta no topo da tela, no meio." :ligada="config.ilha.retratil" @trocar="(retratil) => mudar({ ilha: { retratil } })" />
  <Linha chave nome="Avisar quando a música trocar" sobre="Mostra o nome da nova música por 4 segundos." :ligada="config.ilha.avisarTroca" @trocar="(avisarTroca) => mudar({ ilha: { avisarTroca } })" />
</template>
