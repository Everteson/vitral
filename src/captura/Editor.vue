<script setup lang="ts">
// Rabiscar a captura: caneta, marca-texto, seta, caixa, texto e borrar. Copia e salva só quando a pessoa pede.
import { marcarLente } from "../cartoes";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import Icone, { type NomeIcone } from "../Icone.vue";
import { editorImagem, editorLer, editorUsar, fecharJanela, mostrarJanela, moverVidro, ouvir, type NoEditor } from "../ponte";
import { tema } from "../temas";
import { cores, letra, pintar, type Ferramenta, type Rabisco } from "./rabisco";

// Janela comum, que se estica: o vidro cobre ela inteira, como no Acervo.
const vidro = () => moverVidro([{ x: 0, y: 0, w: innerWidth, h: innerHeight, r: tema.value.raioPainel }], 1, 0, tema.value.comVidro);
watch(tema, () => void vidro()); marcarLente(); ouvir("vidro", () => void vidro());
const tela = ref<HTMLCanvasElement>(), quadro = ref<HTMLElement>(), nota = ref<HTMLTextAreaElement>(), dados = ref<NoEditor>(), fundo = shallowRef<ImageBitmap>();
const feitos = ref<Rabisco[]>([]), voltados = ref<Rabisco[]>([]), agora = shallowRef<Rabisco | null>(null), ferramenta = ref<Ferramenta>("seta"), cor = ref(cores[0]), grosso = ref(5), dizer = ref(""), fazendo = ref(false), escrevendo = ref<{ x: number; y: number; texto: string } | null>(null), zoom = ref(1);
const ferramentas: { id: Ferramenta; nome: string; icone: NomeIcone; tecla: string }[] = [{ id: "seta", nome: "Seta", icone: "seta", tecla: "1" }, { id: "caixa", nome: "Caixa", icone: "quadrado", tecla: "2" }, { id: "caneta", nome: "Caneta", icone: "lapis", tecla: "3" }, { id: "marca", nome: "Marca-texto", icone: "marcador", tecla: "4" }, { id: "texto", nome: "Texto", icone: "texto", tecla: "5" }, { id: "borrar", nome: "Borrar", icone: "borrar", tecla: "6" }];
const grossuras = [3, 5, 9];

async function carregar() {
  try {
    const d = await editorLer(), b = await editorImagem(d.id); dados.value = d; fundo.value?.close(); fundo.value = await createImageBitmap(new Blob([b], { type: "image/png" }));
    feitos.value = []; voltados.value = []; escrevendo.value = null; dizer.value = "";
    await nextTick(); const t = tela.value!; t.width = d.largura; t.height = d.altura; caber(); desenhar();
  } catch (e) { dizer.value = String(e); }
}
/** Mostra inteira, e nunca maior que o tamanho de verdade. */
function caber() { const q = quadro.value, d = dados.value; if (q && d) zoom.value = Math.min(1 / devicePixelRatio, (q.clientWidth - 24) / d.largura, (q.clientHeight - 24) / d.altura); }
let pedido = 0;
function desenhar() {
  cancelAnimationFrame(pedido);
  pedido = requestAnimationFrame(() => { const c = tela.value?.getContext("2d", { willReadFrequently: true }); if (!c || !fundo.value) return; c.clearRect(0, 0, c.canvas.width, c.canvas.height); c.drawImage(fundo.value, 0, 0); for (const r of feitos.value) pintar(c, r); if (agora.value) pintar(c, agora.value); });
}
/** O traço acompanha o tamanho em que a imagem aparece, para ficar igual numa grande e numa pequena. */
const medida = computed(() => grosso.value / (zoom.value * devicePixelRatio));
const ponto = (e: PointerEvent): [number, number] => { const r = tela.value!.getBoundingClientRect(); return [(e.clientX - r.x) / zoom.value, (e.clientY - r.y) / zoom.value]; };
function guardar(r: Rabisco) { feitos.value.push(r); voltados.value = []; dizer.value = ""; desenhar(); }
function descer(e: PointerEvent) {
  if (e.button || !fundo.value) return;
  if (escrevendo.value) return largarTexto();
  const p = ponto(e);
  if (ferramenta.value === "texto") { e.preventDefault(); escrevendo.value = { x: p[0], y: p[1], texto: "" }; void nextTick(() => nota.value?.focus()); return; }
  tela.value!.setPointerCapture(e.pointerId); agora.value = { tipo: ferramenta.value, cor: cor.value, grosso: medida.value, pontos: [p] }; desenhar();
}
function mover(e: PointerEvent) {
  const r = agora.value; if (!r) return;
  const livre = r.tipo === "caneta" || r.tipo === "marca"; let p = ponto(e);
  // Com Shift a seta sai reta e a caixa sai quadrada.
  if (e.shiftKey && !livre) { const [x, y] = r.pontos[0], [dx, dy] = [p[0] - x, p[1] - y]; if (r.tipo === "seta") p = Math.abs(dx) > Math.abs(dy) * 2 ? [p[0], y] : Math.abs(dy) > Math.abs(dx) * 2 ? [x, p[1]] : [p[0], y + Math.abs(dx) * Math.sign(dy)]; else { const l = Math.max(Math.abs(dx), Math.abs(dy)); p = [x + l * Math.sign(dx || 1), y + l * Math.sign(dy || 1)]; } }
  if (e.shiftKey && r.tipo === "marca") p = [p[0], r.pontos[0][1]];
  agora.value = { ...r, pontos: livre ? [...r.pontos, p] : [r.pontos[0], p] }; desenhar();
}
function soltar() { const r = agora.value; agora.value = null; if (!r) return; const [a, b] = [r.pontos[0], r.pontos[r.pontos.length - 1]]; if (r.tipo === "caneta" || r.tipo === "marca" || Math.hypot(b[0] - a[0], b[1] - a[1]) > 4) guardar(r); else desenhar(); }
function largarTexto() { const t = escrevendo.value; escrevendo.value = null; if (t?.texto.trim()) guardar({ tipo: "texto", cor: cor.value, grosso: medida.value, pontos: [[t.x, t.y]], texto: t.texto.trimEnd() }); }
function desfazer() { const r = feitos.value.pop(); if (r) { voltados.value.push(r); desenhar(); } }
function refazer() { const r = voltados.value.pop(); if (r) { feitos.value.push(r); desenhar(); } }

async function usar(acao: "copiar" | "salvar" | "acervo" | "letras", fechar = false) {
  largarTexto(); if (!dados.value || fazendo.value) return;
  fazendo.value = true; await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
  try {
    const b = await new Promise<Blob | null>((r) => tela.value!.toBlob(r, "image/png")); if (!b) throw "A imagem não pôde ser montada.";
    dizer.value = await editorUsar(dados.value.id, acao, new Uint8Array(await b.arrayBuffer())); if (fechar) void fecharJanela();
  } catch (e) { dizer.value = String(e); } finally { fazendo.value = false; }
}
function tecla(e: KeyboardEvent) {
  const k = e.key.toLowerCase();
  if (k === "escape" && !escrevendo.value) return void fecharJanela();
  if (escrevendo.value) { if (k === "escape") { escrevendo.value = null; e.stopPropagation(); e.preventDefault(); } else if (k === "enter" && !e.shiftKey) { e.preventDefault(); largarTexto(); } return; }
  if (e.ctrlKey) { const f = { z: e.shiftKey ? refazer : desfazer, y: refazer, c: () => usar("copiar", true), s: () => usar("salvar") }[k]; if (f) { e.preventDefault(); void f(); } return; }
  const f = ferramentas.find((x) => x.tecla === k); if (f) ferramenta.value = f.id;
}
let olho: ResizeObserver | undefined;
onMounted(async () => { olho = new ResizeObserver(caber); olho.observe(quadro.value!); addEventListener("keydown", tecla, true); ouvir("editar", () => void carregar()); await carregar(); await vidro(); await mostrarJanela(); });
onBeforeUnmount(() => { olho?.disconnect(); removeEventListener("keydown", tecla, true); });
</script>

<template>
  <div class="editor-captura placa" @contextmenu.prevent>
    <header data-tauri-drag-region>
      <div class="grupo-botoes"><button v-for="f in ferramentas" :key="f.id" :aria-pressed="ferramenta === f.id" :aria-label="f.nome" :title="`${f.nome} (${f.tecla})`" @click="ferramenta = f.id"><Icone :nome="f.icone" :tamanho="17" /></button></div>
      <div class="grupo-botoes cores"><button v-for="c in cores" :key="c" :aria-pressed="cor === c" :aria-label="`Cor ${c}`" :disabled="ferramenta === 'borrar'" @click="cor = c"><i :style="{ background: c }" /></button></div>
      <div class="grupo-botoes"><button v-for="g in grossuras" :key="g" :aria-pressed="grosso === g" :aria-label="`Traço de ${g} pontos`" :disabled="ferramenta === 'borrar'" @click="grosso = g"><i class="traco" :style="{ width: `${g + 3}px`, height: `${g + 3}px` }" /></button></div>
      <div class="grupo-botoes"><button :disabled="!feitos.length" aria-label="Desfazer" title="Desfazer (Ctrl + Z)" @click="desfazer"><Icone nome="desfazer" :tamanho="16" /></button><button :disabled="!voltados.length" aria-label="Refazer" title="Refazer (Ctrl + Y)" @click="refazer"><Icone nome="refazer" :tamanho="16" /></button></div>
      <button class="fechar" aria-label="Fechar" title="Fechar (Esc)" @click="fecharJanela"><Icone nome="fechar" :tamanho="12" /></button>
    </header>
    <div ref="quadro" class="quadro">
      <div v-if="dados" class="folha" :style="{ width: `${dados.largura * zoom}px`, height: `${dados.altura * zoom}px` }">
        <canvas ref="tela" :class="{ escreve: ferramenta === 'texto' }" @pointerdown="descer" @pointermove="mover" @pointerup="soltar" @pointercancel="soltar" />
        <textarea v-if="escrevendo" ref="nota" v-model="escrevendo.texto" rows="1" spellcheck="false" aria-label="Texto" :style="{ left: `${escrevendo.x * zoom}px`, top: `${escrevendo.y * zoom}px`, color: cor, fontSize: `${letra(medida) * zoom}px` }" @blur="largarTexto" />
      </div>
    </div>
    <footer><small>{{ dizer || (dados ? `${dados.largura} × ${dados.altura}` : "") }}</small>
      <button class="com-nome" :disabled="fazendo" @click="usar('letras')">Copiar texto</button><button v-if="dados?.para" class="com-nome" :disabled="fazendo" @click="usar('acervo')">Salvar em {{ dados.para }}</button><button class="com-nome" :disabled="fazendo" title="Ctrl + S" @click="usar('salvar')">Salvar como</button><button class="com-nome principal" :disabled="fazendo" title="Copia e fecha (Ctrl + C)" @click="usar('copiar', true)">Copiar</button></footer>
  </div>
</template>

<style>
.editor-captura { position: absolute; inset: 0; display: flex; flex-direction: column; overflow: hidden; border-radius: min(8px, var(--raio-painel)); --placa: var(--placa-cheia); font-size: var(--letra) }
.editor-captura header { display: flex; flex: none; align-items: center; gap: 14px; height: 54px; padding: 0 12px 0 14px }
.editor-captura .grupo-botoes { display: flex; gap: 2px }
.editor-captura .grupo-botoes button { width: 32px; height: 32px; border-radius: calc(var(--raio-campo) - 2px); background: none; box-shadow: none }
.editor-captura .grupo-botoes button:hover { background: var(--botao-foco) }
.editor-captura .grupo-botoes [aria-pressed="true"] { background: var(--ligado); color: var(--no-ligado) }
.editor-captura .cores button { width: 26px }
.editor-captura .cores [aria-pressed="true"] { background: none; box-shadow: inset 0 0 0 2px var(--ligado) }
.editor-captura .cores i { width: 14px; height: 14px; border-radius: 50%; box-shadow: 0 0 0 1px #00000040, inset 0 0 0 1px #ffffff40 }
.editor-captura .traco { border-radius: 50%; background: currentColor }
.editor-captura header .fechar { margin-left: auto }
.editor-captura .quadro { display: grid; flex: 1; place-items: center; min-height: 0; margin: 0 14px; overflow: hidden; border-radius: var(--raio-campo); background: var(--campo) }
.editor-captura .folha { position: relative; box-shadow: 0 4px 22px #00000066 }
.editor-captura canvas { display: block; width: 100%; height: 100%; cursor: crosshair; touch-action: none }
.editor-captura canvas.escreve { cursor: text }
.editor-captura textarea { position: absolute; min-width: 60px; padding: 0; border: 0; outline: 1px dashed currentColor; outline-offset: 4px; resize: none; overflow: hidden; field-sizing: content; font-family: "Segoe UI", sans-serif; font-weight: 600; line-height: 1.25; white-space: pre; background: none; user-select: text }
.editor-captura footer { display: flex; flex: none; align-items: center; gap: 8px; height: 58px; padding: 0 14px 0 18px }
.editor-captura footer small { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
.editor-captura .com-nome { flex: none; width: auto; max-width: 220px; height: 34px; padding: 0 16px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; border-radius: var(--raio-campo) }
.editor-captura .principal { background: var(--ligado); color: var(--no-ligado) }
.editor-captura button:focus-visible { outline: 2px solid var(--ligado); outline-offset: 2px }
</style>
