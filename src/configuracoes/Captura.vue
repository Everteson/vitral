<script setup lang="ts">
import { config, mudar } from "../config";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
const quadros = [{ id: "30", nome: "30 por segundo" }, { id: "60", nome: "60 por segundo" }];
const depois = [{ id: "ilha", nome: "Copiar e avisar na ilha" }, { id: "editor", nome: "Abrir o editor" }] as const;
</script>

<template>
  <h2>Captura</h2>
  <Linha chave nome="Usar a nossa captura" sobre="Congela a tela para marcar um pedaço, clicar numa janela, gravar um vídeo ou pegar o texto de uma imagem." :ligada="config.captura.ligada" @trocar="(ligada) => mudar({ captura: { ligada } })" />
  <template v-if="config.captura.ligada">
    <Linha chave nome="Abrir com Win + Shift + S" sobre="Desligado, a tecla volta a ser do Windows. Em tela cheia ela também é dele." :ligada="config.captura.tecla" @trocar="(tecla) => mudar({ captura: { tecla } })" />
    <Linha chave nome="Abrir com Print Screen" :ligada="config.captura.print" @trocar="(print) => mudar({ captura: { print } })" />
    <Linha chave nome="Salvar um arquivo" sobre="Na pasta Capturas de tela, dentro de Imagens. Desligado, a captura só é copiada, e dá para salvar depois pelo aviso ou pelo editor." :ligada="config.captura.salvar" @trocar="(salvar) => mudar({ captura: { salvar } })" />
    <Escolha nome="Depois de marcar" sobre="Nos dois a imagem já fica copiada: Ctrl + V cola numa conversa ou numa pasta." :valor="config.captura.editar ? 'editor' : 'ilha'" :opcoes="[...depois]" @trocar="(d) => mudar({ captura: { editar: d === 'editor' } })" />

    <h3>Gravação</h3>
    <Linha chave nome="Abrir com Win + Shift + R" sobre="Já no modo vídeo. De novo, com uma gravação andando, para e salva." :ligada="config.captura.gravar" @trocar="(gravar) => mudar({ captura: { gravar } })" />
    <Linha chave nome="Gravar o som do PC" sobre="Como cada gravação começa. Na barra dá para mudar só naquela." :ligada="config.captura.som" @trocar="(som) => mudar({ captura: { som } })" />
    <Linha chave nome="Gravar o microfone" sobre="Do mesmo jeito: aqui é o começo, e a barra muda só naquela." :ligada="config.captura.mic" @trocar="(mic) => mudar({ captura: { mic } })" />
    <Escolha nome="Imagens" sobre="60 fica mais liso em jogo, e o arquivo sai maior. Salva em Vídeos, na pasta de gravações do Windows, e já fica copiado para colar." :valor="String(config.captura.quadros)" :opcoes="quadros" @trocar="(q) => mudar({ captura: { quadros: +q } })" />
  </template>
</template>
