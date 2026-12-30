<script setup lang="ts">
import { config, mudar } from "../config";
import { acervoAbrir } from "../ponte";
import Escolha from "./Escolha.vue";
import Indice from "./Indice.vue";
import Linha from "./Linha.vue";
const vistas = [{ id: "lista", nome: "Lista" }, { id: "grade", nome: "Grade" }] as const;
</script>

<template>
  <h2>Acervo</h2>
  <Linha nome="Explorador de arquivos" sobre="Também na bandeja. O acesso rápido e os recentes são os mesmos do Windows."><button class="com-texto" @click="acervoAbrir()">Abrir</button></Linha>
  <Linha chave nome="Usar no lugar do Explorer" sobre="Vale para o dock, o Iniciar e o Win + E. Desligou, tudo volta a ser do Windows." :ligada="config.acervo.noLugar" @trocar="(noLugar) => mudar({ acervo: { noLugar } })" />
  <Linha v-if="config.acervo.noLugar" chave nome="Pastas abertas por outros programas" sobre="O &quot;mostrar na pasta&quot; do navegador e afins cai no Acervo. Não muda nada no registro do Windows." :ligada="config.acervo.tomar" @trocar="(tomar) => mudar({ acervo: { tomar } })" />
  <Linha v-if="config.acervo.noLugar" chave nome="Ctrl + G em Abrir e Salvar como" sobre="Leva a janela do outro programa para a pasta aberta no Acervo. De novo, vai para a próxima." :ligada="config.acervo.saltar" @trocar="(saltar) => mudar({ acervo: { saltar } })" />
  <Indice />
  <Escolha nome="Pasta nova abre em" sobre="Cada pasta lembra a última escolha." :valor="config.acervo.vista" :opcoes="[...vistas]" @trocar="(vista) => mudar({ acervo: { vista } })" />
  <Linha chave nome="Mostrar os ocultos" sobre="Também com Ctrl + H. Os do próprio Windows continuam fora." :ligada="config.acervo.ocultos" @trocar="(ocultos) => mudar({ acervo: { ocultos } })" />
  <Linha chave nome="Somar o tamanho das pastas" sobre="Aparece na coluna do tamanho. Em HD cheio pode demorar, então vem desligado." :ligada="config.acervo.tamanhos" @trocar="(tamanhos) => mudar({ acervo: { tamanhos } })" />
  <Linha chave nome="Mostrar o final do nome" sobre="O .jpg, .pdf e afins." :ligada="config.acervo.finais" @trocar="(finais) => mudar({ acervo: { finais } })" />
</template>

<style>
.linha-opcao .com-texto { flex: none; width: auto; height: 32px; padding: 0 16px; border-radius: calc(var(--raio-campo) - 2px) }
</style>
