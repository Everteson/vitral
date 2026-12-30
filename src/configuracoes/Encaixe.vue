<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { config, mudar, type Divisao, type PedacoDeTela } from "../config";
import { abrir, cortar, inteira, mover, tirar, type Caminho, type Risco } from "../encaixe/divisao";
import Icone from "../Icone.vue";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";

const vaos = [{ id: "0", nome: "Nenhum" }, { id: "4", nome: "Pequeno" }, { id: "8", nome: "Médio" }, { id: "16", nome: "Grande" }];
const qual = ref(0), quadro = ref<HTMLElement>(), rascunho = ref<PedacoDeTela | null>(null), certeza = ref(false);
const lista = computed(() => config.value.encaixe.divisoes), atual = computed<Divisao | undefined>(() => lista.value[qual.value]);
const desenho = computed(() => abrir(rascunho.value ?? atual.value?.parte ?? inteira()));
const guardar = (divisoes: Divisao[], telas = config.value.encaixe.telas) => mudar({ encaixe: { divisoes, telas } });
const comParte = (parte: PedacoDeTela) => guardar(lista.value.map((d, i) => (i === qual.value ? { ...d, parte } : d)));
function escolher(i: number) { qual.value = i; certeza.value = false; }
async function nova() { await guardar([...lista.value, { nome: `Minha ${lista.value.length + 1}`, parte: cortar(inteira(), [], "v") }]); escolher(lista.value.length - 1); }
/** Quem usava a que saiu passa para a primeira, e as de depois descem um número. */
async function apagar() { if (!certeza.value) { certeza.value = true; return; } const i = qual.value; escolher(Math.max(0, i - 1)); await guardar(lista.value.filter((_, n) => n !== i), config.value.encaixe.telas.map((t) => (t === i ? 0 : t > i ? t - 1 : t))); }
const renomear = (e: Event) => { const nome = (e.target as HTMLInputElement).value.trim().slice(0, 40); if (nome) void guardar(lista.value.map((d, i) => (i === qual.value ? { ...d, nome } : d))); };
const pct = (v: number) => `${v * 100}%`;

// ---------- mover um risco ----------
let puxando: { r: Risco; id: number } | null = null;
function pegar(e: PointerEvent, r: Risco) { if (e.button) return; puxando = { r, id: e.pointerId }; (e.currentTarget as Element).setPointerCapture(e.pointerId); rascunho.value = atual.value!.parte; }
function puxar(e: PointerEvent) {
  if (!puxando || !rascunho.value) return;
  const q = quadro.value!.getBoundingClientRect(), [x, y, l, a] = puxando.r.area;
  rascunho.value = mover(rascunho.value, puxando.r.onde, puxando.r.corte === "v" ? ((e.clientX - q.x) / q.width - x) / l : ((e.clientY - q.y) / q.height - y) / a);
}
async function soltar() { if (!puxando) return; puxando = null; const p = rascunho.value; if (p) await comParte(p); rascunho.value = null; }
onBeforeUnmount(() => (puxando = null));
const posicao = (r: Risco) => { const [x, y, l, a] = r.area, p = desenho.value.partes.find((q) => r.onde.every((n, i) => q.onde[i] === n) && q.onde[r.onde.length] === 1)!.area; return r.corte === "v" ? { left: pct(p[0]), top: pct(y), height: pct(a) } : { top: pct(p[1]), left: pct(x), width: pct(l) }; };
const cortarParte = (onde: Caminho, c: "v" | "h") => comParte(cortar(atual.value!.parte, onde, c));
</script>

<template>
  <h2>Encaixe</h2>
  <Linha chave nome="Encaixar janelas nas partes da tela" sobre="Cada tela tem a sua divisão. As setas com Win continuam do Windows." :ligada="config.encaixe.ligado" @trocar="(ligado) => mudar({ encaixe: { ligado } })" />
  <template v-if="config.encaixe.ligado">
    <Linha chave nome="Arrastar com Shift" sobre="Segure Shift enquanto leva uma janela, e as partes aparecem. Soltou, ela encaixa." :ligada="config.encaixe.arrastar" @trocar="(arrastar) => mudar({ encaixe: { arrastar } })" />
    <Linha chave nome="Abrir com Win + Z" sobre="Escolhe o lugar da janela da frente, e guarda a arrumação de todas." :ligada="config.encaixe.tecla" @trocar="(tecla) => mudar({ encaixe: { tecla } })" />
    <Linha chave nome="Parar o mouse no maximizar" sobre="Mostra as suas divisões ali, no lugar das do Windows. Desligado, o menu dele volta." :ligada="config.encaixe.maximizar" @trocar="(maximizar) => mudar({ encaixe: { maximizar } })" />
    <Linha chave nome="Cada app abre onde ficou" sobre="Vale para os que você encaixou alguma vez." :ligada="config.encaixe.lembrar" @trocar="(lembrar) => mudar({ encaixe: { lembrar } })" />
    <Escolha nome="Espaço entre as janelas" :valor="String(config.encaixe.vao)" :opcoes="vaos" @trocar="(v) => mudar({ encaixe: { vao: +v } })" />
    <h3>Divisões</h3>
    <div class="lista-divisoes"><button v-for="(d, i) in lista" :key="i" :class="{ atual: i === qual }" :title="d.nome" @click="escolher(i)"><span><i v-for="(p, n) in abrir(d.parte).partes" :key="n" :style="{ left: pct(p.area[0]), top: pct(p.area[1]), width: pct(p.area[2]), height: pct(p.area[3]) }" /></span></button><button v-if="lista.length < 12" class="mais" aria-label="Nova divisão" title="Nova divisão" @click="nova"><Icone nome="mais" /></button></div>
    <div v-if="atual" class="desenho-divisao">
      <header><input :value="atual.nome" type="text" maxlength="40" spellcheck="false" aria-label="Nome da divisão" @change="renomear" /><button class="com-texto" :disabled="lista.length < 2" @click="apagar">{{ certeza ? "Apagar mesmo?" : "Apagar" }}</button></header>
      <div ref="quadro" class="tela-dividida">
        <div v-for="(p, n) in desenho.partes" :key="p.onde.join()" :style="{ left: pct(p.area[0]), top: pct(p.area[1]), width: pct(p.area[2]), height: pct(p.area[3]) }"><b>{{ n + 1 }}</b><span><button aria-label="Dividir em colunas" title="Dividir em colunas" @click="cortarParte(p.onde, 'v')"><Icone nome="dividir" :tamanho="13" /></button><button class="deitado" aria-label="Dividir em linhas" title="Dividir em linhas" @click="cortarParte(p.onde, 'h')"><Icone nome="dividir" :tamanho="13" /></button><button v-if="p.onde.length" aria-label="Tirar" title="Tirar" @click="comParte(tirar(atual!.parte, p.onde))"><Icone nome="fechar" :tamanho="10" /></button></span></div>
        <i v-for="r in desenho.riscos" :key="`r${r.onde.join()}`" :class="r.corte" :style="posicao(r)" @pointerdown="pegar($event, r)" @pointermove="puxar" @pointerup="soltar" @pointercancel="soltar" />
      </div>
      <p class="fontes">Arraste os riscos para mudar o tamanho. Cada tela usa a última que você escolher no Win + Z.</p>
    </div>
  </template>
</template>

<style>
.lista-divisoes { display: flex; flex-wrap: wrap; gap: 6px }
.lista-divisoes button { width: 64px; height: 44px; padding: 5px; border-radius: calc(var(--raio-campo) - 2px); background: var(--campo) }
.lista-divisoes .atual { box-shadow: inset 0 0 0 2px var(--ligado) }
.lista-divisoes span { position: relative; width: 100%; height: 100% }
.lista-divisoes i { position: absolute; border: 1px solid transparent; background: var(--apagado); background-clip: padding-box; border-radius: 3px }
.lista-divisoes .mais { width: 44px }
.desenho-divisao { margin-top: 10px; padding: 12px; border-radius: var(--raio-campo); background: var(--campo) }
.desenho-divisao header { display: flex; gap: 8px; margin-bottom: 10px }
.desenho-divisao input { flex: 1; min-width: 0; height: 32px; padding: 0 12px; border: 0; outline: 0; font: inherit; color: var(--texto); border-radius: calc(var(--raio-campo) - 2px); background: var(--campo); user-select: text }
.desenho-divisao .com-texto { flex: none; width: auto; height: 32px; padding: 0 16px; border-radius: calc(var(--raio-campo) - 2px) }
.tela-dividida { position: relative; aspect-ratio: 16 / 9; touch-action: none }
.tela-dividida > div { position: absolute; display: grid; place-items: center; align-content: center; gap: 6px; overflow: hidden; border: 2px solid transparent; border-radius: 9px; background: var(--botao); background-clip: padding-box }
.tela-dividida b { font-size: 18px; font-weight: 600; opacity: 0.7 }
.tela-dividida span { display: flex; gap: 4px; opacity: 0; transition: opacity 0.12s }
.tela-dividida > div:is(:hover, :focus-within) span { opacity: 1 }
.tela-dividida span button { justify-content: center; width: 26px; height: 26px; margin: 0; padding: 0; border-radius: var(--raio-botao); background: var(--botao); color: var(--texto) }
.tela-dividida .deitado svg { rotate: 90deg }
.tela-dividida > i { position: absolute; z-index: 1 }
.tela-dividida > i::after { content: ""; position: absolute; border-radius: 2px; background: var(--texto-2); opacity: 0; transition: opacity 0.12s }
.tela-dividida > i:hover::after { opacity: 1 }
.tela-dividida > .v { width: 12px; translate: -6px 0; cursor: col-resize }
.tela-dividida > .v::after { inset: 12px 5px }
.tela-dividida > .h { height: 12px; translate: 0 -6px; cursor: row-resize }
.tela-dividida > .h::after { inset: 5px 12px }
</style>
