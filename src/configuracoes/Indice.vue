<script setup lang="ts">
// A chave da busca no PC inteiro. Aparece no Iniciar e no Acervo, que usam a mesma lista.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { config, mudar } from "../config";
import { indiceEstado, indiceRapido, type EstadoDoIndice } from "../ponte";
import Icone from "../Icone.vue";
import Linha from "./Linha.vue";

// Enquanto a lista do PC é lida pela primeira vez, mostra até onde foi.
const estado = ref<EstadoDoIndice>(), numero = (n: number) => n.toLocaleString("pt-BR");
let bate = 0;
onMounted(() => { const ver = async () => { estado.value = await indiceEstado().catch(() => undefined); }; void ver(); bate = window.setInterval(ver, 1000); });
onBeforeUnmount(() => clearInterval(bate));
const sobreIndice = computed(() => {
  const e = estado.value, tudo = e?.prontos.reduce((a, p) => a + p[1], 0) ?? 0;
  if (!config.value.indice.ligado || !e?.ligado) return "Lê o nome de tudo uma vez, e depois acha qualquer arquivo enquanto você digita, aqui e no Acervo. A lista fica só neste PC.";
  if (e.lendo) return `Lendo ${e.lendo} pela primeira vez: ${numero(e.lidos)} itens. Disco de prato demora alguns minutos.`;
  return `Pronta, com ${numero(tudo)} itens em ${e.prontos.map((p) => p[0]).join(", ")}. Ela acompanha sozinha o que muda.`;
});
const erro = ref(""), pedindo = ref(false);
async function rapida() { erro.value = ""; pedindo.value = true; try { await indiceRapido(); estado.value = await indiceEstado(); } catch (e) { erro.value = String(e); } pedindo.value = false; }
const sobreRapida = computed(() => {
  const r = estado.value?.rapida;
  if (r?.andando) return r.disco ? `Lendo ${r.disco}: ${numero(r.lidos)} itens.` : "Esperando a sua aprovação na tela do Windows.";
  return erro.value || r?.recado || "Lê a tabela de nomes do disco em vez de abrir pasta por pasta. O Windows pede a sua aprovação, e a permissão vale só para essa leitura.";
});
</script>

<template>
  <Linha chave nome="Procurar no PC inteiro" :sobre="sobreIndice" :ligada="config.indice.ligado" @trocar="(ligado) => mudar({ indice: { ligado } })" />
  <Linha v-if="config.indice.ligado && estado?.ligado" nome="Ler os discos como administrador" :sobre="sobreRapida"><button class="com-texto ler-discos" :disabled="pedindo || estado.rapida.andando" @click="rapida"><Icone nome="cadeado" :tamanho="16" />{{ estado.rapida.andando ? "Lendo" : "Ler agora" }}</button></Linha>
</template>

<style>
.linha-opcao .com-texto.ler-discos { display: inline-flex; flex: none; align-items: center; justify-content: center; gap: 8px; width: auto; min-width: 124px; height: 38px; padding: 0 16px; white-space: nowrap }
.linha-opcao .com-texto.ler-discos svg { flex: none }
</style>
