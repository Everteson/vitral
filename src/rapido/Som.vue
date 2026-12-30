<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar } from "../cartoes";
import Icone, { type NomeIcone } from "../Icone.vue";
import { painelAlternar, brilhoLer, brilhoMudar, somLer, somMudar, type Monitor, type Som } from "../ponte";
import { suave } from "../suave";
import Deslizante from "./Deslizante.vue";

const som = ref<Som | null>(null), monitores = ref<Monitor[]>(JSON.parse(localStorage.getItem("monitores") ?? "[]")), escolhendo = ref(false), erro = ref("");
const baixo = location.hash.endsWith("-baixo");
let mexeu = -Infinity;
async function ler() {
  // Enquanto a pessoa arrasta, quem manda é ela.
  if (performance.now() - mexeu < 900) return;
  try { const s = await somLer(); if (performance.now() - mexeu >= 900) som.value = s; erro.value = ""; } catch (e) { erro.value = `Sem saída de som: ${e}`; }
}
void esperar(ler());
// O brilho vem pelo cabo do monitor e demora; até chegar, vale o último que vimos.
const brilhos = brilhoLer().then((m) => { monitores.value = m; localStorage.setItem("monitores", JSON.stringify(m)); });
if (!monitores.value.length) void esperar(brilhos);
const bate = window.setInterval(ler, 1000);
onBeforeUnmount(() => clearInterval(bate));

const mandarVolume = suave((v: number) => somMudar({ volume: v, mudo: false }));
const mandarBrilho = [0, 1, 2, 3].map((i) => suave((v: number) => brilhoMudar(monitores.value[i].id, v)));
const saida = computed(() => som.value?.saidas.find((s) => s.atual));

function volume(v: number) { if (!som.value) return; mexeu = performance.now(); som.value.volume = v; som.value.mudo = false; void mandarVolume(v); }
function mudo() { if (!som.value) return; mexeu = performance.now(); som.value.mudo = !som.value.mudo; void somMudar({ mudo: som.value.mudo }); }
function brilho(i: number, v: number) { monitores.value[i].brilho = v; void mandarBrilho[i]?.(v); }
async function usar(id: string) {
  if (!som.value) return;
  mexeu = performance.now();
  som.value.saidas.forEach((s) => (s.atual = s.id === id));
  await somMudar({ saida: id }).catch((e) => (erro.value = `Não trocou: ${e}`));
  mexeu = -Infinity; escolhendo.value = false; void ler();
}
/** "Alto-falantes (Realtek Audio)" vira o nome e, menor, o aparelho. */
const partes = (nome: string) => /^(.*?)\s*\((.*)\)$/.exec(nome)?.slice(1) ?? [nome, ""];
</script>

<template>
  <article class="som placa" data-cartao>
    <div v-if="som" class="faixa">
      <button :aria-label="som.mudo ? 'Ativar som' : 'Silenciar'" :aria-pressed="som.mudo" @click="mudo"><Icone :nome="som.mudo ? 'mudo' : 'volume'" :tamanho="18" /></button>
      <Deslizante nome="Volume" :valor="som.volume" :apagado="som.mudo" @mudar="volume" />
      <span class="numero">{{ Math.round(som.volume * 100) }}</span>
    </div>
    <p v-else-if="erro" class="fraco">{{ erro }}</p>
    <button v-if="som && saida" class="saida" :aria-expanded="escolhendo" @click="escolhendo = !escolhendo"><Icone :nome="saida.tipo as NomeIcone" :tamanho="16" /><span>{{ partes(saida.nome)[0] }}<small>{{ partes(saida.nome)[1] }}</small></span><Icone :nome="escolhendo ? 'cima' : 'baixo'" :tamanho="14" /></button>
    <ul v-if="escolhendo && som">
      <li v-for="s in som.saidas.filter((s) => !s.atual)" :key="s.id"><button class="saida" @click="usar(s.id)"><Icone :nome="s.tipo as NomeIcone" :tamanho="16" /><span>{{ partes(s.nome)[0] }}<small>{{ partes(s.nome)[1] }}</small></span></button></li>
      <li v-if="som.saidas.length < 2" class="fraco">Só existe esta saída.</li>
    </ul>
    <button v-if="som" class="saida" @click="painelAlternar('mixer', baixo)"><Icone nome="lista" :tamanho="16" /><span>Volume de cada app</span><Icone nome="direita" :tamanho="14" /></button>
    <div v-for="(m, i) in monitores" :key="m.id" class="faixa">
      <span class="icone" :title="`Brilho do monitor ${i + 1}`"><Icone nome="sol" :tamanho="18" /><sub v-if="monitores.length > 1">{{ i + 1 }}</sub></span>
      <Deslizante :nome="`Brilho do monitor ${i + 1}`" :valor="m.brilho" @mudar="(v) => brilho(i, v)" />
      <span class="numero">{{ Math.round(m.brilho * 100) }}</span>
    </div>
  </article>
</template>

<style>
.som { padding: 12px }
.som .faixa { display: flex; align-items: center; gap: 10px; min-height: 34px }
.som .faixa > button, .som .icone { flex: none; display: grid; place-items: center; position: relative; width: 30px; height: 30px }
.som .icone sub { position: absolute; right: -1px; bottom: 0; font-size: 10px; line-height: 1 }
.som .numero { width: 26px; text-align: right; color: var(--texto-2); font-variant-numeric: tabular-nums }
.som .saida { display: flex; align-items: center; gap: 10px; width: 100%; height: 38px; margin: 4px 0; padding: 0 10px; background: var(--campo); border-radius: var(--raio-campo) }
.som .saida:hover { background: var(--botao) }
.som .saida:active { scale: 1 }
.som .saida span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.som .saida small { margin-left: 6px; font-size: var(--letra-2); color: var(--texto-2) }
.som ul { margin: 0; padding: 0; list-style: none }
.som ul .saida { margin: 0 0 4px; background: none }
.som ul .saida:hover { background: var(--campo) }
</style>
