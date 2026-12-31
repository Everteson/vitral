<script setup lang="ts">
import { computed, ref } from "vue";
import { config, mudar } from "../config";
import { atualizarInstalar, atualizarLer, atualizarOlhar, ouvir, type EstadoAtualizar } from "../ponte";
import Linha from "./Linha.vue";

const e = ref<EstadoAtualizar | null>(null);
void atualizarLer().then((x) => (e.value = x));
ouvir("atualizar", (x) => (e.value = x));
const agora = computed(() => {
  const x = e.value;
  if (!x) return "";
  if (x.erro) return x.erro;
  if (x.fazendo === "olhando") return "Perguntando ao GitHub…";
  if (x.fazendo === "baixando") return "Baixando e conferindo. O Vitral fecha e volta sozinho.";
  if (x.nova) return x.instalado ? "Leva uns segundos e mantém as suas configurações." : "Este é o portátil: baixe o novo na página e troque o arquivo.";
  return x.olhou ? "É a versão mais nova." : "";
});
/** As notas vêm em Markdown: aqui bastam os títulos e os itens. O que vem depois de "Qual baixar" é para quem está no site. */
const notas = computed(() => (e.value?.nova?.notas ?? "").split(/\n#+\s*Qual baixar/)[0].split("\n").map((l) => l.trim()).filter((l) => l && !/^#+\s*O que há de novo/i.test(l) && !l.includes("/compare/")).map((l) => {
  const limpo = l.replace(/^#+\s*|^[-*]\s+/, "").replace(/\*\*|`/g, "").replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
  return { texto: limpo, titulo: /^#/.test(l) || /^\*\*[^*]+\*\*$/.test(l) };
}));
</script>

<template>
  <h2>Atualização</h2>
  <Linha v-if="e" :nome="e.nova ? `Saiu o Vitral ${e.nova.versao}` : `Vitral ${e.aqui}`" :sobre="agora">
    <button v-if="e.nova" class="com-texto" :disabled="!!e.fazendo" @click="atualizarInstalar()">{{ e.instalado ? "Atualizar" : "Abrir a página" }}</button>
    <button v-else class="com-texto" :disabled="!!e.fazendo" @click="atualizarOlhar()">Procurar</button>
  </Linha>
  <Linha chave nome="Avisar quando sair versão nova" sobre="Pergunta ao GitHub três vezes por dia e conta na ilha. Só instala quando você manda." :ligada="config.atualizar.avisar" @trocar="(avisar) => mudar({ atualizar: { avisar } })" />
  <div v-if="notas.length" class="notas-da-versao"><component :is="n.titulo ? 'b' : 'p'" v-for="(n, i) in notas" :key="i">{{ n.texto }}</component></div>
</template>

<style>
.notas-da-versao { margin-top: 6px; padding: 10px 14px 12px; border-radius: var(--raio-campo); background: var(--campo); line-height: 1.5; user-select: text }
.notas-da-versao b { display: block; margin-top: 10px; font-weight: 600 }
.notas-da-versao b:first-child { margin-top: 0 }
.notas-da-versao p { margin: 2px 0 0; color: var(--texto-2) }
</style>
