<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import { lenteMudar, temaCriar, temasPasta } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import { carregarTodos, problemas, tema, temas } from "../temas";

const nome = ref(""), erro = ref(""), erroLente = ref("");
/** Ao ligar, o Vitral mede a tela por uns dois segundos e desiste se ela ficar lenta. */
const trocarLente = (sim: boolean) => { if (sim) erroLente.value = "Medindo se a tela continua lisa…"; return lenteMudar(sim).then(() => { erroLente.value = ""; }, (e) => { erroLente.value = `Não liguei: ${e}`; }); };
onMounted(carregarTodos);
/** Copia o tema de fábrica mais próximo do que está em uso, já aplica e abre a pasta. */
async function criar() {
  const n = nome.value.trim(), t = temas.value[config.value.tema] ?? temas.value.vidro;
  if (!n) { erro.value = "Dê um nome ao tema."; return; }
  erro.value = "";
  try {
    const id = await temaCriar(n, t.base, { ...tema.value, base: t.base, nome: n, autor: "" });
    nome.value = "";
    await carregarTodos(); await mudar({ tema: id }); await temasPasta(id);
  } catch (e) { erro.value = `Não criei: ${e}`; }
}
const sobreIcones = computed(() => ({
  originais: "Como cada app fez o dele.",
  estilo: "No tema de pixel eles viram pixel art, com as próprias cores. Nos outros ficam como são.",
  tema: "Todos pintados com as duas cores do tema.",
})[config.value.icones] + " Para trocar um só, clique nele com o botão direito, no dock.");
</script>

<template>
  <h2>Tema</h2>
  <div class="temas">
    <button v-for="(t, id) in temas" :key="id" class="tema" :class="{ atual: config.tema === id }" :aria-pressed="config.tema === id" @click="mudar({ tema: id })">
      <span class="amostra" :data-tema="id" :data-base="t.base">
        <span class="placa"><i class="quadro" /><i class="traco" /><i class="traco curto" /></span>
      </span>
      {{ t.nome }}<small v-if="t.autor">por {{ t.autor }}</small>
    </button>
  </div>

  <Escolha class="icones-apps" nome="Ícones dos apps" :sobre="sobreIcones" :valor="config.icones" :opcoes="[{ id: 'originais', nome: 'Originais' }, { id: 'estilo', nome: 'Estilo do tema' }, { id: 'tema', nome: 'Cores do tema' }]" @trocar="(icones) => mudar({ icones })" />
  <Linha class="icones-apps" chave nome="Borda curva no vidro" :sobre="tema.comVidro ? 'O que está atrás dobra na borda, como numa lente. Usa um pouco mais da placa de vídeo.' : 'Só aparece nos temas de vidro, e este não é um deles.'" :ligada="config.lente" @trocar="trocarLente" />
  <p v-if="erroLente" class="fontes">{{ erroLente }}</p>

  <h3>Criar um tema</h3>
  <div class="grupo">
    <form @submit.prevent="criar"><input v-model="nome" type="text" maxlength="40" placeholder="Nome do tema novo" aria-label="Nome do tema novo" /><button aria-label="Criar tema"><Icone nome="mais" /></button></form>
    <button class="achado" @click="temasPasta('')"><Icone nome="painel" :tamanho="14" />Abrir a pasta de temas</button>
  </div>
  <p class="fontes">{{ erro || "Ele começa igual ao tema atual. Mude os arquivos da pasta, ou peça para um agente seguir o TEMAS.md, e a tela acompanha na hora." }}</p>
  <template v-if="problemas.length">
    <h3>Temas com problema</h3>
    <ul class="grupo ruins"><li v-for="p in problemas" :key="p.id"><b>{{ p.id }}</b><span>{{ p.erros.join(" ") }}</span></li></ul>
  </template>
</template>

<style>
.icones-apps { margin-top: 10px }
.temas { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 10px }
.tema { display: block; width: auto; height: auto; padding: 6px 6px 8px; text-align: center; border-radius: var(--raio-campo); background: var(--campo); box-shadow: none }
.tema:hover { background: var(--botao) }
.tema.atual { box-shadow: inset 0 0 0 2px var(--ligado) }
.tema small { display: block; font-size: var(--letra-2); color: var(--texto-2) }
.amostra { display: grid; place-items: center; width: 100%; height: 92px; margin-bottom: 6px; border-radius: calc(var(--raio-campo) - 4px); background: radial-gradient(circle at 25% 20%, #f7b7a3, transparent 55%), radial-gradient(circle at 80% 85%, #4fb8c4, transparent 55%), #6b5bb5 }
.amostra .placa { position: relative; width: 132px; height: 44px; border-radius: var(--raio-campo); backdrop-filter: blur(8px) }
.amostra i { position: absolute; left: 44px; top: 14px; width: 74px; height: 5px; border-radius: var(--raio-chave); background: var(--texto) }
.amostra i.curto { top: 25px; width: 46px; background: var(--texto-2) }
.amostra i.quadro { left: 10px; top: 10px; width: 24px; height: 24px; border-radius: calc(var(--raio-chave) / 2); background: var(--ligado) }
.ruins li { align-items: baseline; padding: 6px 8px }
.grupo.ruins li > span { overflow: visible; padding: 0; white-space: normal; color: var(--texto-2) }
</style>
