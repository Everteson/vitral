<script setup lang="ts">
// Os widgets de uma tela. A janela cobre a tela toda, mas só os cartões existem para o mouse (`widgets.rs`).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
import { config, mudar, type Widget } from "../config";
import Icone from "../Icone.vue";
import { marcarLente } from "../cartoes";
import { configAbrirEm, mostrarJanela, moverVidro, ouvir, widgetsMouse, widgetsTelas, widgetsVistos, type Cartao } from "../ponte";
import { tema } from "../temas";
import Atalhos from "./Atalhos.vue";
import Calendario from "./Calendario.vue";
import Clima from "./Clima.vue";
import Musica from "./Musica.vue";
import Notas from "./Notas.vue";
import Pc from "./Pc.vue";
import Relogio from "./Relogio.vue";
import { encostar, medida, nomeDoTam, prender, tipos, type Tam } from "./tipos";
import { vivo } from "./vivo";

const partes: Record<string, Component> = { relogio: Relogio, clima: Clima, musica: Musica, pc: Pc, notas: Notas, calendario: Calendario, atalhos: Atalhos };
const tela = Number(location.hash.split("-")[1] ?? 1) - 1;
const espaco = ref({ largura: innerWidth, altura: innerHeight });
const levando = ref<{ id: string; x: number; y: number } | null>(null), menu = ref<{ id: string; x: number; y: number } | null>(null);
const daqui = computed(() => config.value.widgets.lista.filter((w) => w.tela === tela && partes[w.tipo]).map((w) => { const l = levando.value; return l?.id === w.id ? { ...w, x: l.x, y: l.y } : { ...w, ...prender(w, w.tam, espaco.value) }; }));
const guardar = (lista: Widget[]) => mudar({ widgets: { lista } });
const trocar = (id: string, m: Partial<Widget>) => guardar(config.value.widgets.lista.map((w) => (w.id === id ? { ...w, ...m } : w)));

// ---------- o vidro e o mouse acompanham os cartões ----------
marcarLente();
const caixaDoMenu = ref<HTMLElement>(); let apareceu = false, pedido = 0, antes = "";
async function levar() {
  const v: Cartao[] = daqui.value.map((w) => { const [l, a] = medida(w.tam); return { x: w.x, y: w.y, w: l, h: a, r: tema.value.raioPainel }; });
  const m = caixaDoMenu.value; if (m) v.push({ x: m.offsetLeft, y: m.offsetTop, w: m.offsetWidth, h: m.offsetHeight, r: tema.value.raioPainel });
  const agora = JSON.stringify([v, tema.value]); if (!v.length || agora === antes) return;
  antes = agora; await moverVidro(v, tema.value.forca, 0, tema.value.comVidro);
  if (!apareceu) { apareceu = true; await mostrarJanela(); }
}
const pedir = () => { cancelAnimationFrame(pedido); pedido = requestAnimationFrame(() => void levar()); };
watch([daqui, tema, menu], async () => { await nextTick(); if (apareceu) pedir(); else void levar(); }, { immediate: true });
const mediu = () => { espaco.value = { largura: innerWidth, altura: innerHeight }; };
onMounted(async () => { addEventListener("resize", mediu); ouvir("vidro", () => { antes = ""; pedir(); }); ouvir("widgets-vistos", (v) => (vivo.value = v)); vivo.value = await widgetsVistos(); });
onBeforeUnmount(() => { removeEventListener("resize", mediu); clearTimeout(fecha); });

// ---------- arrastar ----------
let pega: { w: Widget; dx: number; dy: number; x: number; y: number; andou: boolean } | null = null, soltou = 0;
function pegar(e: PointerEvent, w: Widget) {
  if (e.button || config.value.widgets.travados || (e.target as HTMLElement).closest(".onda.movel")) return;
  pega = { w, dx: e.clientX - w.x, dy: e.clientY - w.y, x: e.clientX, y: e.clientY, andou: false };
}
function mexer(e: PointerEvent) {
  const p = pega; if (!p) return;
  if (!(e.buttons & 1)) { pega = null; levando.value = null; return; }
  if (!p.andou) { if (Math.hypot(e.clientX - p.x, e.clientY - p.y) < 6) return; p.andou = true; menu.value = null; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
  levando.value = { id: p.w.id, ...encostar({ x: e.clientX - p.dx, y: e.clientY - p.dy }, p.w.tam, daqui.value.filter((o) => o.id !== p.w.id), espaco.value) };
}
async function largar() {
  const p = pega, l = levando.value; pega = null;
  if (!p?.andou || !l) return;
  soltou = Date.now();
  // Solto em outra tela, ele muda para lá.
  const m = await widgetsMouse().catch(() => null), outra = m && m[0] !== tela ? (await widgetsTelas())[m[0]] : null;
  await (outra ? trocar(p.w.id, { tela: m![0], ...prender({ x: m![1] - p.dx, y: m![2] - p.dy }, p.w.tam, outra) }) : trocar(p.w.id, { x: l.x, y: l.y })).catch(() => {});
  levando.value = null;
}
/** O clique que termina um arrasto não aperta o botão que estava embaixo. */
const engolir = (e: MouseEvent) => { if (Date.now() - soltou < 250) { e.stopPropagation(); e.preventDefault(); } };

// ---------- botão direito ----------
let fecha = 0;
const LARGO = 210, ALTO = 214;
function abrirMenu(e: MouseEvent, w: Widget) { clearTimeout(fecha); menu.value = { id: w.id, x: Math.min(e.clientX, espaco.value.largura - LARGO - 8), y: Math.min(e.clientY, espaco.value.altura - ALTO - 8) }; sair(); }
/** Fora dos cartões o mouse não é nosso: o menu fecha sozinho quando ele vai embora. */
function sair() { clearTimeout(fecha); fecha = window.setTimeout(() => (menu.value = null), 2200); }
const ficar = () => clearTimeout(fecha);
const doMenu = computed(() => config.value.widgets.lista.find((w) => w.id === menu.value?.id));
function fazer(f: () => unknown) { menu.value = null; void f(); }
</script>

<template>
  <div class="widgets" @contextmenu.prevent>
    <article v-for="w in daqui" :key="w.id" class="widget placa" :class="[`tam-${w.tam}`, { levando: levando?.id === w.id }]" :aria-label="tipos.find((t) => t.id === w.tipo)?.nome" :style="{ left: `${w.x}px`, top: `${w.y}px`, width: `${medida(w.tam)[0]}px`, height: `${medida(w.tam)[1]}px` }"
      @pointerdown="menu = null; pegar($event, w)" @pointermove="mexer" @pointerup="largar" @pointercancel="pega = null; levando = null" @click.capture="engolir" @contextmenu.prevent="abrirMenu($event, w)"><component :is="partes[w.tipo]" :w="w" /></article>
    <nav v-if="menu && doMenu" ref="caixaDoMenu" class="menu-widget placa" role="menu" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @pointerenter="ficar" @pointerleave="sair">
      <div role="group" aria-label="Tamanho"><button v-for="(nome, t) in nomeDoTam" :key="t" role="menuitemradio" :aria-checked="doMenu.tam === t" @click="fazer(() => trocar(doMenu!.id, { tam: t as Tam }))">{{ nome }}</button></div>
      <button v-if="doMenu.tipo === 'relogio'" role="menuitem" @click="fazer(() => trocar(doMenu!.id, { estilo: doMenu!.estilo ? '' : 'ponteiros' }))"><Icone nome="relogio" :tamanho="16" />{{ doMenu.estilo ? "Mostrar números" : "Mostrar ponteiros" }}</button>
      <button role="menuitem" @click="fazer(() => mudar({ widgets: { travados: !config.widgets.travados } }))"><Icone nome="cadeado" :tamanho="16" />{{ config.widgets.travados ? "Destravar todos" : "Travar todos no lugar" }}</button>
      <button role="menuitem" @click="fazer(() => configAbrirEm('widgets'))"><Icone nome="engrenagem" :tamanho="16" />Configurar</button>
      <button role="menuitem" @click="fazer(() => guardar(config.widgets.lista.filter((x) => x.id !== doMenu!.id)))"><Icone nome="fechar" :tamanho="16" />Tirar da tela</button>
    </nav>
  </div>
</template>

<style>
.widgets { position: relative; height: 100%; overflow: hidden; font-size: var(--letra); text-shadow: var(--sombra-texto) }
.widget, .menu-widget { position: absolute; overflow: hidden; border-radius: var(--raio-painel); --placa: var(--placa-media) }
.widget.levando { z-index: 1 }
.widget .vazio { display: grid; place-items: center; align-content: center; gap: 8px; height: 100%; text-align: center; font-size: var(--letra-2); color: var(--texto-2) }
.menu-widget { z-index: 2; width: 210px; padding: 6px; --placa: var(--placa-cheia) }
.menu-widget > button { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 32px; padding: 0 10px; border-radius: var(--raio-campo); background: none; box-shadow: none }
.menu-widget > button:hover { background: var(--botao-foco) }
.menu-widget div { display: flex; gap: 4px; margin-bottom: 6px }
.menu-widget div button { flex: 1; width: auto; height: 28px; padding: 0; border-radius: var(--raio-campo); font-size: var(--letra-2) }
.menu-widget [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
</style>
