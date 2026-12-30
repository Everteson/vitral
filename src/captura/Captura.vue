<script setup lang="ts">
// A tela congelada, onde se marca o pedaço. Existe uma destas por monitor, escondida; quem chama é o Rust (`captura/mod.rs`).
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icone from "../Icone.vue";
import { capturaComeco, capturaCor, capturaFim, capturaModo, capturaPronta, capturaSair, capturaTela, mostrarJanela, moverVidro, ouvir, type ModoDaCaptura } from "../ponte";
import { entre, hex, janelaEm, lupaEm, type Area } from "./area";

const LUPA = 13, PONTO = 9;
const tela = ref<HTMLCanvasElement>(), vidro = ref<HTMLCanvasElement>(), aberta = ref(false), modo = ref<ModoDaCaptura>("imagem"), mouse = ref<{ x: number; y: number } | null>(null), cor = ref("");
const largura = ref(1), altura = ref(1), escala = ref(devicePixelRatio);
let janelas: number[][] = [], comeco: { x: number; y: number } | null = null, vez = 0;
const marcada = ref<Area | null>(null), pintura = () => tela.value?.getContext("2d", { willReadFrequently: true });
/** O que sai se soltar agora: o pedaço marcado, ou a janela embaixo do mouse. */
const alvo = computed<Area | undefined>(() => marcada.value ?? (mouse.value ? janelaEm(janelas, mouse.value.x, mouse.value.y) ?? { x: 0, y: 0, l: largura.value, a: altura.value } : undefined));
const css = (v: number) => `${v / escala.value}px`;

async function abrir() {
  const esta = ++vez, c = await capturaComeco().catch(() => null);
  if (!c || esta !== vez) return;
  const b = await capturaTela().catch(() => null), t = tela.value;
  if (!b || !t || esta !== vez) return;
  largura.value = t.width = c.largura; altura.value = t.height = c.altura; janelas = c.janelas; marcada.value = null; comeco = null; modo.value = c.modo; escala.value = devicePixelRatio;
  pintura()!.putImageData(new ImageData(new Uint8ClampedArray(b), c.largura, c.altura), 0, 0);
  mouse.value = c.mouse && { x: c.mouse[0], y: c.mouse[1] }; aberta.value = true;
  // Sem vidro nenhum, mas é este pedido que tira a moldura do Windows da janela.
  await nextTick(); olhar(); await moverVidro([{ x: 0, y: 0, w: innerWidth, h: innerHeight, r: 0 }], 0, 0, false); await mostrarJanela(); escala.value = devicePixelRatio;
}
/** A imagem de uma tela inteira pesa: some da memória assim que não precisa mais. */
function fechar() { vez++; aberta.value = false; mouse.value = null; marcada.value = null; if (tela.value) tela.value.width = tela.value.height = 1; }

const ponto = (e: PointerEvent) => ({ x: Math.min(largura.value - 1, Math.max(0, Math.floor(e.clientX * escala.value))), y: Math.min(altura.value - 1, Math.max(0, Math.floor(e.clientY * escala.value))) });
function descer(e: PointerEvent) { if (e.button || (e.target as Element).closest("nav")) return; (e.currentTarget as Element).setPointerCapture(e.pointerId); comeco = mouse.value = ponto(e); }
function mover(e: PointerEvent) {
  mouse.value = ponto(e);
  // Tremer a mão no clique não vira um recorte de três pontos.
  if (comeco && (marcada.value || Math.hypot(mouse.value.x - comeco.x, mouse.value.y - comeco.y) > 5)) marcada.value = entre(comeco.x, comeco.y, mouse.value.x, mouse.value.y, largura.value, altura.value);
  olhar();
}
function soltar(e: PointerEvent) { if (e.button || !comeco) return; mouse.value = ponto(e); comeco = null; if (alvo.value) terminar(alvo.value); }
function terminar(a: Area) { void capturaFim([a.x, a.y, a.l, a.a], modo.value).catch(() => void capturaSair()); }
const inteira = () => terminar({ x: 0, y: 0, l: largura.value, a: altura.value });

/** Pinta a lupa e lê a cor do ponto. */
function olhar() {
  const m = mouse.value, v = vidro.value?.getContext("2d"), p = pintura();
  if (!m || !v || !p) return;
  const [r, g, b] = p.getImageData(m.x, m.y, 1, 1).data, meio = (LUPA - 1) / 2;
  cor.value = hex(r, g, b);
  v.imageSmoothingEnabled = false; v.fillStyle = "#000"; v.fillRect(0, 0, LUPA * PONTO, LUPA * PONTO);
  v.drawImage(tela.value!, m.x - meio, m.y - meio, LUPA, LUPA, 0, 0, LUPA * PONTO, LUPA * PONTO);
  v.strokeStyle = r + g + b > 380 ? "#000" : "#fff"; v.strokeRect(meio * PONTO + 0.5, meio * PONTO + 0.5, PONTO - 1, PONTO - 1);
}
const lupa = computed(() => mouse.value && lupaEm(mouse.value.x / escala.value, mouse.value.y / escala.value, largura.value / escala.value, altura.value / escala.value, LUPA * PONTO + 8, LUPA * PONTO + 32));

function tecla(e: KeyboardEvent) {
  if (!aberta.value) return;
  const k = e.key.toLowerCase(), m = mouse.value;
  if (k === "escape") { if (marcada.value) { marcada.value = null; comeco = null; } else void capturaSair(); }
  else if (k === "enter" || k === "f") inteira();
  else if (k === "t") void capturaModo(modo.value === "texto" ? "imagem" : "texto");
  else if (k === "v") void capturaModo(modo.value === "video" ? "imagem" : "video");
  else if (k === "c" && cor.value) void capturaCor(cor.value);
  // Um ponto por vez, para acertar a beirada.
  else if (m && ["arrowleft", "arrowright", "arrowup", "arrowdown"].includes(k)) {
    const q = e.shiftKey ? 10 : 1; mouse.value = { x: Math.min(largura.value - 1, Math.max(0, m.x + (k === "arrowright" ? q : k === "arrowleft" ? -q : 0))), y: Math.min(altura.value - 1, Math.max(0, m.y + (k === "arrowdown" ? q : k === "arrowup" ? -q : 0))) };
    if (comeco) marcada.value = entre(comeco.x, comeco.y, mouse.value.x, mouse.value.y, largura.value, altura.value);
    olhar();
  } else return;
  e.preventDefault();
}
onMounted(async () => { addEventListener("keydown", tecla); ouvir("captura", (abre) => void (abre ? abrir() : fechar())); ouvir("captura-modo", (m) => (modo.value = m)); if (await capturaPronta()) void abrir(); });
onBeforeUnmount(() => removeEventListener("keydown", tecla));
</script>

<template>
  <main class="tela-captura" :class="{ congelada: aberta }" @pointerdown="descer" @pointermove="mover" @pointerup="soltar" @pointerleave="comeco || (mouse = null)" @contextmenu.prevent="capturaSair()">
    <canvas ref="tela" :style="{ width: css(largura), height: css(altura) }" />
    <div v-if="alvo" class="marcada" :class="{ janela: !marcada }" :style="{ left: css(alvo.x), top: css(alvo.y), width: css(alvo.l), height: css(alvo.a) }"><small :class="{ dentro: alvo.y / escala < 34 }">{{ alvo.l }} × {{ alvo.a }}</small></div>
    <div v-else class="escuro" />
    <nav v-show="!marcada" @pointerdown.stop @pointerup.stop>
      <button role="radio" tabindex="-1" :aria-checked="modo === 'imagem'" @click="capturaModo('imagem')"><Icone nome="captura" :tamanho="15" />Imagem</button><button role="radio" tabindex="-1" :aria-checked="modo === 'video'" title="Grava o pedaço em vídeo (V)" @click="capturaModo('video')"><Icone nome="filmadora" :tamanho="15" />Vídeo</button><button role="radio" tabindex="-1" :aria-checked="modo === 'texto'" title="Copia o texto que estiver no pedaço (T)" @click="capturaModo('texto')"><Icone nome="texto" :tamanho="15" />Texto</button><i />
      <button tabindex="-1" title="Enter" @click="inteira"><Icone nome="monitor" :tamanho="15" />Tela inteira</button><button class="so-icone" tabindex="-1" aria-label="Cancelar" title="Cancelar (Esc)" @click="capturaSair()"><Icone nome="fechar" :tamanho="12" /></button>
    </nav>
    <div v-show="lupa" class="lupa" :style="lupa ? { left: `${lupa.x}px`, top: `${lupa.y}px` } : {}"><canvas ref="vidro" :width="LUPA * PONTO" :height="LUPA * PONTO" /><span><i :style="{ background: cor }" />{{ cor }}<small>C copia</small></span></div>
  </main>
</template>

<style>
.tela-captura { position: fixed; inset: 0; overflow: hidden; cursor: crosshair; visibility: hidden; font-size: var(--letra); touch-action: none }
.tela-captura.congelada { visibility: visible }
.tela-captura > canvas { position: absolute; left: 0; top: 0 }
.tela-captura .escuro { position: absolute; inset: 0; background: #00000073 }
.tela-captura .marcada { position: absolute; outline: 1.5px solid #fff; box-shadow: 0 0 0 9999px #00000073; pointer-events: none }
.tela-captura .marcada.janela { outline: 2px solid var(--ligado); box-shadow: 0 0 0 9999px #0000005c }
.tela-captura .marcada small { position: absolute; left: 0; top: -28px; padding: 3px 8px; border-radius: 6px; font-size: var(--letra-2); font-variant-numeric: tabular-nums; white-space: nowrap; color: #fff; background: #000000b3 }
.tela-captura .marcada small.dentro { left: 8px; top: 8px }
.tela-captura nav { position: absolute; left: 50%; top: 24px; translate: -50% 0; display: flex; align-items: center; gap: 4px; padding: 6px; border-radius: var(--raio-campo); cursor: default; color: var(--texto); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 10px 30px #00000073 }
.tela-captura nav button { display: flex; align-items: center; gap: 8px; width: auto; height: 32px; padding: 0 12px; border-radius: calc(var(--raio-campo) - 4px); background: none }
.tela-captura nav button:hover { background: var(--botao-foco) }
.tela-captura nav [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado) }
.tela-captura nav .so-icone { padding: 0 10px }
.tela-captura nav > i { width: 1px; height: 18px; margin: 0 4px; background: var(--separador) }
.tela-captura .lupa { position: absolute; overflow: hidden; padding: 4px; border-radius: 10px; pointer-events: none; color: #fff; background: #000000c9; box-shadow: 0 6px 20px #00000080 }
.tela-captura .lupa canvas { display: block; border-radius: 6px }
.tela-captura .lupa span { display: flex; align-items: center; gap: 6px; height: 24px; padding: 0 4px; font: 12px "Cascadia Mono", Consolas, monospace }
.tela-captura .lupa span i { width: 11px; height: 11px; border-radius: 3px; box-shadow: inset 0 0 0 1px #ffffff59 }
.tela-captura .lupa span small { margin-left: auto; font: 11px var(--fonte); color: #ffffffb3 }
</style>
