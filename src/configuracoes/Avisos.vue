<script setup lang="ts">
import { config, mudar } from "../config";
import Linha from "./Linha.vue";
</script>

<template>
  <h2>Notificações</h2>
  <Linha chave nome="Mostrar na ilha quando chegam" sobre="O balão do Windows fica quieto enquanto o Vitral está aberto." :ligada="config.ilha.recados" @trocar="(recados) => mudar({ ilha: { recados } })" />
  <Linha chave nome="Agrupar por app" sobre="Mostra a mais nova de cada app, com a quantidade. O número abre as outras." :ligada="config.avisos.agrupar" @trocar="(agrupar) => mudar({ avisos: { agrupar } })" />
  <Linha chave nome="Fotos e imagens" sobre="A foto de quem mandou, com o app no canto, e a figura que vier junto. Ficam só na memória." :ligada="config.avisos.imagens" @trocar="(imagens) => mudar({ avisos: { imagens } })" />
</template>
