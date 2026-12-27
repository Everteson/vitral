<script setup lang="ts">
import { config, mudar } from "../config";
import Linha from "./Linha.vue";
</script>

<template>
  <h2>Barra de cima</h2>
  <Linha chave nome="Mostrar a barra de cima" sobre="Energia, notas, microfone, rede, som, hora e notificações." :ligada="config.topo.ligada" @trocar="(ligada) => mudar({ topo: { ligada } })" />
  <Linha v-if="config.topo.ligada" chave nome="Sempre visível" sobre="Reserva o topo da tela, e as janelas maximizadas ficam abaixo dela. Desligada, ela desce com o mouse no topo da tela, no meio ou nos cantos." :ligada="config.topo.fixa" @trocar="(fixa) => mudar({ topo: { fixa } })" />
</template>
