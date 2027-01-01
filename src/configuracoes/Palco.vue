<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { config, mudar, type App } from "../config";
import { dockFixados, palcoAbrir, palcoJogos, widgetsTelas, type Jogo } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";

const c = computed(() => config.value.palco), padrao = ref<App[]>([]), jogos = ref<Jogo[]>([]), telas = ref(1);
onMounted(async () => {
  telas.value = (await widgetsTelas().catch(() => [])).length || 1;
  if (!c.value.apps) padrao.value = await dockFixados().catch(() => []);
  if (c.value.escondidos.length) jogos.value = await palcoJogos().catch(() => []);
});
const lista = computed(() => Array.from({ length: telas.value }, (_, i) => ({ id: String(i), nome: i ? `Tela ${i + 1}` : "Principal" })));
const nome = (id: string) => jogos.value.find((j) => j.id === id)?.nome ?? id;
</script>

<template>
  <h2>Palco</h2>
  <Linha chave nome="Usar o PC pelo controle" sobre="Uma tela cheia com jogos, apps e o PC, feita para o sofá. Desligado, o controle nem é lido." :ligada="c.ligado" @trocar="(ligado) => mudar({ palco: { ligado } })" />
  <template v-if="c.ligado">
    <Linha nome="Abrir agora" sobre="Também funciona pelo teclado: setas, Enter e Esc."><button class="com-texto" @click="palcoAbrir">Abrir</button></Linha>
    <Linha chave nome="Abrir quando o controle ligar" sobre="No meio de um jogo ou vídeo em tela cheia, ele espera." :ligada="c.abrir" @trocar="(abrir) => mudar({ palco: { abrir } })" />
    <Linha chave nome="Fechar quando o controle desligar" sobre="Espera 10 segundos, e só fecha se o Palco estiver na frente. Um filme ou jogo aberto por ele continua." :ligada="c.fechar" @trocar="(fechar) => mudar({ palco: { fechar } })" />
    <Linha chave nome="Botão Xbox abre o painel" sobre="Por cima de qualquer programa. A barra de jogos do Windows deixa de usar o botão, e volta quando você desligar aqui." :ligada="c.botao" @trocar="(botao) => mudar({ palco: { botao } })" />
    <Linha chave nome="Mostrar FPS no jogo" sobre="Um contador no canto, com a placa de vídeo e o processador. Os quadros vêm do modo administrador do Pulso, atualizado. Em jogo de tela cheia exclusiva ele não aparece: use janela sem bordas." :ligada="c.fps" @trocar="(fps) => mudar({ palco: { fps } })" />
    <Linha chave nome="Vibrar ao ligar" :ligada="c.vibrar" @trocar="(vibrar) => mudar({ palco: { vibrar } })" />
    <Escolha v-if="telas > 1" nome="Em qual tela abre" :valor="String(c.tela)" :opcoes="lista" @trocar="(t) => mudar({ palco: { tela: +t } })" />
    <template v-if="c.escondidos.length"><h3>Jogos escondidos</h3><Linha v-for="id in c.escondidos" :key="id" :nome="nome(id)"><button class="com-texto" @click="mudar({ palco: { escondidos: c.escondidos.filter((x) => x !== id) } })">Mostrar</button></Linha></template>
    <ListaApps :apps="c.apps ?? padrao" :maximo="40" @mudar="(apps) => mudar({ palco: { apps } })" />
  </template>
</template>
