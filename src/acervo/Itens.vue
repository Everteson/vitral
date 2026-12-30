<script setup lang="ts">
// A lista e a grade. Só existe na tela o que está à vista, então o tamanho da pasta não pesa.
import { computed, markRaw, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { config } from "../config";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { acervoTipos } from "../ponte";
import { abrirItens, caminhoDe, itemEm, novaAba, ordenarPor, passo, posicaoDe, quantos, semLugar, semPasta, type Aba, type Ordem } from "./abas";
import Miniatura from "./Miniatura.vue";
import { finalDe, icone, juntar, partir, quando, tamanho, temMiniatura } from "./pasta";
import { medirLista, somaDe } from "./somas";
import { acabarNome, arrastar, levando, marcados, recortados, renomeando, semFinal, sobre } from "./tarefas";

const props = defineProps<{ aba: Aba }>();
const emit = defineEmits<{ menu: [e: MouseEvent, item: number] }>();
const LINHA = 30, CELULA = { l: 124, a: 128 }, MARGEM = 6, SOBRA = 5;
const rolo = ref<HTMLElement>(), topo = ref(0), medida = ref({ l: 0, a: 0 });
const grade = computed(() => props.aba.vista === "grade");
const colunas = computed(() => (grade.value ? Math.max(1, Math.floor((medida.value.l - MARGEM * 2) / CELULA.l)) : 1));
const passoY = computed(() => (grade.value ? CELULA.a : LINHA)), total = computed(() => quantos(props.aba));
const altura = computed(() => Math.ceil(total.value / colunas.value) * passoY.value + MARGEM * 2);
const larguraCel = computed(() => (grade.value ? (medida.value.l - MARGEM * 2) / colunas.value : 0));

const somada = (c: string) => { const s = somaDe(c); return s === undefined ? "…" : s ? tamanho(s.tam) : ""; };
const visiveis = computed(() => {
  const a = props.aba, p = a.pasta;
  if (!p || !medida.value.a) return [];
  const de = Math.max(0, Math.floor((topo.value - MARGEM) / passoY.value) - SOBRA) * colunas.value;
  const ate = Math.min(total.value, (Math.ceil((topo.value + medida.value.a) / passoY.value) + SOBRA) * colunas.value), onde = semPasta(passo(a).caminho) ? "" : passo(a).caminho;
  // Cada lugar da tela é reaproveitado por quem chega: rolar não cria nem apaga nada.
  const lugares = (Math.ceil(medida.value.a / passoY.value) + SOBRA * 2 + 2) * colunas.value, v = [];
  for (let pos = de; pos < ate; pos++) {
    const i = itemEm(a, pos);
    if (i >= p.n) break;
    const inteiro = p.nome(i), [dentro, nome] = p.achados || p.lixeira ? partir(inteiro) : ["", inteiro], pasta = p.ePasta(i), final = pasta ? "" : finalDe(nome), aqui = caminhoDe(a, i);
    v.push({ lugar: pos % lugares, pos, i, pasta, final, nome: config.value.acervo.finais || !final ? nome : nome.slice(0, -final.length), inteiro, dica: p.lixeira ? juntar(dentro, nome) : inteiro, dentro, icone: p.lixeira ? (pasta ? "tipo:pasta" : `tipo:${final}`) : icone(p, i, nome, dentro ? juntar(onde, dentro) : onde), mini: grade.value && temMiniatura(p, i, nome), caminho: aqui, marca: p.data[i],
      data: quando(p.data[i]), tam: !pasta ? tamanho(p.tam[i]) : config.value.acervo.tamanhos ? somada(aqui) : "", apagado: p.oculto(i) || recortados.value.has(aqui), nuvem: p.naNuvem(i), marcado: a.marcados.has(i), foco: a.foco === i && (a.marcados.size !== 1 || !a.marcados.has(i)),
      estilo: grade.value ? { transform: `translate(${MARGEM + (pos % colunas.value) * larguraCel.value}px, ${MARGEM + Math.floor(pos / colunas.value) * CELULA.a}px)`, width: `${larguraCel.value}px` } : { transform: `translateY(${MARGEM + pos * LINHA}px)` } });
  }
  return v;
});

// O nome do tipo vem do Windows, uma vez para cada terminação.
const tipos = shallowRef<Record<string, string>>({ pasta: "Pasta" }), pedidos = new Set<string>();
watch(visiveis, (v) => {
  if (grade.value) return;
  const faltam = [...new Set(v.filter((x) => !x.pasta).map((x) => x.final))].filter((f) => !pedidos.has(f));
  if (!faltam.length) return;
  faltam.forEach((f) => pedidos.add(f));
  void acervoTipos(faltam).then((r) => (tipos.value = { ...tipos.value, ...r }));
});

watch(() => (config.value.acervo.tamanhos && !grade.value && !props.aba.lendo ? visiveis.value.filter((v) => v.pasta).map((v) => v.caminho).join("\n") : ""), (v) => medirLista(props.aba.id, v ? v.split("\n") : []), { immediate: true });
watch(() => props.aba.id, (_, velha) => medirLista(velha, []));

// ---------- rolagem ----------
function rolou() { topo.value = rolo.value!.scrollTop; passo(props.aba).rolagem = topo.value; }
const olho = new ResizeObserver(() => { const r = rolo.value; if (r) medida.value = { l: r.clientWidth, a: r.clientHeight }; });
onMounted(() => { olho.observe(rolo.value!); });
onBeforeUnmount(() => { olho.disconnect(); medirLista(props.aba.id, []); });
function mostrarPos(pos: number) {
  const r = rolo.value;
  if (!r || pos < 0) return;
  const y = MARGEM + Math.floor(pos / colunas.value) * passoY.value;
  if (y < r.scrollTop + MARGEM) r.scrollTop = Math.max(0, y - MARGEM); else if (y + passoY.value > r.scrollTop + r.clientHeight - MARGEM) r.scrollTop = y + passoY.value - r.clientHeight + MARGEM;
}
watch(() => [props.aba.id, props.aba.rolarPara.vez] as const, async () => {
  const a = props.aba, para = passo(a).rolagem;
  await nextTick();
  if (a.id !== props.aba.id || !rolo.value) return;
  if (a.rolarPara.foco && a.foco >= 0) { const pos = posicaoDe(a, a.foco), r = rolo.value; r.scrollTop = Math.max(0, MARGEM + Math.floor(pos / colunas.value) * passoY.value - r.clientHeight / 3); } else rolo.value.scrollTop = para;
  topo.value = rolo.value.scrollTop;
}, { immediate: true });

// ---------- marcar ----------
const trocar = (s: Set<number>) => { props.aba.marcados = markRaw(s); };
function ate(pos: number, somar: boolean) {
  const a = props.aba, de = Math.max(0, posicaoDe(a, a.ancora)), s = somar ? new Set(a.marcados) : new Set<number>();
  for (let p = Math.min(de, pos); p <= Math.max(de, pos); p++) s.add(itemEm(a, p));
  trocar(s);
}
function marcar(i: number, e: { ctrlKey: boolean; shiftKey: boolean }) {
  const a = props.aba;
  if (e.shiftKey) ate(posicaoDe(a, i), e.ctrlKey);
  else if (e.ctrlKey) { const s = new Set(a.marcados); if (!s.delete(i)) s.add(i); trocar(s); a.ancora = i; }
  else { trocar(new Set([i])); a.ancora = i; }
  a.foco = i;
}
/** Clicar num que já está marcado só desmarca os outros ao soltar, porque pode ser o começo de um arrasto. */
let soltando = -1;
function apertar(e: PointerEvent, i: number) {
  e.stopPropagation();
  rolo.value?.focus({ preventScroll: true });
  soltando = -1;
  if (e.button === 1) { e.preventDefault(); if (props.aba.pasta!.ePasta(i)) void novaAba(caminhoDe(props.aba, i), null, false); return; }
  if (e.button === 0) pegou = { x: e.clientX, y: e.clientY };
  if (props.aba.marcados.has(i) && !e.ctrlKey && !e.shiftKey) { soltando = i; props.aba.foco = i; return; }
  marcar(i, e);
}
function soltar(e: PointerEvent, i: number) { if (e.button === 0 && soltando === i) marcar(i, e); soltando = -1; pegou = null; }

// Arrastar: apertou num item e andou um pouco com o botão segurado.
let pegou: { x: number; y: number } | null = null;
function puxar(e: PointerEvent) {
  if (!pegou || !(e.buttons & 1) || Math.abs(e.clientX - pegou.x) + Math.abs(e.clientY - pegou.y) < 7) return;
  pegou = null; soltando = -1;
  void arrastar(marcados(props.aba));
}

// Nome editado na própria linha. Sair do campo vale como confirmar, igual no Explorer.
const editando = (nome: string) => renomeando.value?.aba === props.aba.id && renomeando.value.nome === nome;
const vCampo = { mounted: (el: HTMLInputElement) => { el.focus(); el.setSelectionRange(0, +el.dataset.ate!); } };
let feito = false;
function acabar(e: Event, pasta: boolean, vale: boolean) { if (feito) return; feito = true; const t = (e.target as HTMLInputElement).value; void acabarNome(vale ? t : null, pasta); void nextTick(() => { feito = false; rolo.value?.focus({ preventScroll: true }); }); }

// Laço: arrastar a partir do vazio marca o que ele toca.
const laco = ref<{ x: number; y: number; l: number; a: number } | null>(null);
let origem: { x: number; y: number; antes: Set<number> } | null = null, ultimo = { x: 0, y: 0 }, giro = 0;
function comecarLaco(e: PointerEvent) {
  if (e.button || !props.aba.pasta) return;
  const r = rolo.value!, q = r.getBoundingClientRect();
  r.focus({ preventScroll: true });
  // Em cima da barra de rolagem não é o vazio.
  if (e.clientX - q.x >= r.clientWidth) return;
  origem = { x: e.clientX - q.x, y: e.clientY - q.y + r.scrollTop, antes: e.ctrlKey ? new Set(props.aba.marcados) : new Set() };
  ultimo = { x: e.clientX, y: e.clientY };
  if (!e.ctrlKey) trocar(new Set());
  r.setPointerCapture(e.pointerId);
}
function levarLaco(e: PointerEvent) { if (!origem) return; ultimo = { x: e.clientX, y: e.clientY }; if (!giro) giro = requestAnimationFrame(passoDoLaco); }
function passoDoLaco() {
  giro = 0;
  const r = rolo.value;
  if (!origem || !r) return;
  const q = r.getBoundingClientRect(), fora = ultimo.y < q.y ? ultimo.y - q.y : ultimo.y > q.bottom ? ultimo.y - q.bottom : 0;
  if (fora) { r.scrollTop += Math.max(-40, Math.min(40, fora / 2)); giro = requestAnimationFrame(passoDoLaco); }
  const x = Math.min(Math.max(ultimo.x - q.x, 0), r.clientWidth), y = Math.min(Math.max(ultimo.y - q.y + r.scrollTop, 0), altura.value);
  const c = { x: Math.min(x, origem.x), y: Math.min(y, origem.y), l: Math.abs(x - origem.x), a: Math.abs(y - origem.y) };
  if (!laco.value && c.l + c.a < 6) return;
  laco.value = c;
  const s = new Set(origem.antes), linha = (v: number) => Math.floor((v - MARGEM) / passoY.value), k = colunas.value;
  const c0 = grade.value ? Math.max(0, Math.floor((c.x - MARGEM) / larguraCel.value)) : 0, c1 = grade.value ? Math.min(k - 1, Math.floor((c.x + c.l - MARGEM) / larguraCel.value)) : 0;
  for (let l = Math.max(0, linha(c.y)); l <= linha(c.y + c.a); l++) for (let n = c0; n <= c1; n++) { const pos = l * k + n; if (pos < total.value) s.add(itemEm(props.aba, pos)); }
  trocar(s);
}
function acabarLaco() { origem = null; laco.value = null; cancelAnimationFrame(giro); giro = 0; }

// ---------- teclado ----------
let digitado = "", limpar = 0;
/** Diz se a tecla era daqui. */
function tecla(e: KeyboardEvent): boolean {
  const a = props.aba, n = total.value, k = colunas.value;
  if (!a.pasta) return false;
  if (e.key === "Enter" && !e.altKey) { void abrirItens(a, [...a.marcados].sort((x, y) => x - y)); return true; }
  if (e.key === "a" && e.ctrlKey) { const s = new Set<number>(); for (let p = 0; p < n; p++) s.add(itemEm(a, p)); trocar(s); return true; }
  if (e.key === "Escape" && a.marcados.size) { trocar(new Set()); return true; }
  if (!n || e.altKey) return false;
  const pagina = Math.max(1, Math.floor(medida.value.a / passoY.value) - 1) * k, agora = a.foco < 0 ? -1 : posicaoDe(a, a.foco);
  const anda: Record<string, number> = { ArrowDown: agora + k, ArrowUp: agora - k, ArrowRight: grade.value ? agora + 1 : NaN, ArrowLeft: grade.value ? agora - 1 : NaN, PageDown: agora + pagina, PageUp: agora - pagina, Home: 0, End: n - 1 };
  if (e.key in anda && !Number.isNaN(anda[e.key])) {
    let pos = agora < 0 && e.key !== "End" ? 0 : anda[e.key];
    // Na última linha da grade, que pode estar incompleta, descer vai para o último.
    if (pos >= n) pos = e.key === "PageDown" || Math.floor(agora / k) < Math.floor((n - 1) / k) ? n - 1 : agora;
    if (pos < 0) pos = e.key === "PageUp" ? agora % k : Math.max(agora, 0);
    const i = itemEm(a, pos);
    if (e.ctrlKey && !e.shiftKey) a.foco = i; else marcar(i, { ctrlKey: false, shiftKey: e.shiftKey });
    mostrarPos(pos);
    return true;
  }
  if (e.key === " " && e.ctrlKey && a.foco >= 0) { marcar(a.foco, { ctrlKey: true, shiftKey: false }); return true; }
  // Digitar pula para o nome que começa assim. A mesma letra de novo vai para o próximo.
  if (e.key.length === 1 && !e.ctrlKey && (e.key !== " " || digitado)) {
    clearTimeout(limpar); limpar = window.setTimeout(() => (digitado = ""), 900);
    const letra = e.key.toLowerCase(), repetida = digitado === letra;
    if (!repetida) digitado += letra;
    const de = agora + (digitado.length === 1 ? 1 : 0);
    for (let q = 0; q < n; q++) {
      const pos = (Math.max(0, de) + q) % n, i = itemEm(a, pos);
      if (partir(a.pasta.nome(i))[1].toLowerCase().startsWith(digitado)) { marcar(i, { ctrlKey: false, shiftKey: false }); mostrarPos(pos); break; }
    }
    return true;
  }
  return false;
}
defineExpose({ tecla, focar: () => rolo.value?.focus({ preventScroll: true }) });

function menuDoItem(e: MouseEvent, i: number) { if (!props.aba.marcados.has(i)) marcar(i, { ctrlKey: false, shiftKey: false }); else props.aba.foco = i; emit("menu", e, i); }
const cabecalho: { ordem: Ordem; nome: string }[] = [{ ordem: "nome", nome: "Nome" }, { ordem: "data", nome: "Modificado" }, { ordem: "tipo", nome: "Tipo" }, { ordem: "tamanho", nome: "Tamanho" }];
</script>

<template>
  <div class="itens" :class="{ 'em-grade': grade }">
    <div class="cabecalho">
      <button v-for="c in cabecalho" :key="c.ordem" :class="`col-${c.ordem}`" :aria-pressed="aba.ordem === c.ordem" @click="ordenarPor(aba, c.ordem)">{{ aba.pasta?.lixeira && c.ordem === "data" ? "Apagado" : c.nome }}<Icone v-if="aba.ordem === c.ordem" :nome="aba.desce ? 'baixo' : 'cima'" :tamanho="12" /></button>
    </div>
    <div ref="rolo" class="rolo-itens" :class="{ solta: sobre === passo(aba).caminho }" :data-solta="aba.pasta?.leitura || aba.pasta?.achados || (semLugar(passo(aba).caminho) && !aba.pasta?.lixeira) ? undefined : passo(aba).caminho" tabindex="0" role="listbox" aria-multiselectable="true" @scroll.passive="rolou" @pointerdown="comecarLaco" @pointermove="puxar($event); levarLaco($event)" @dragstart.prevent @pointerup="acabarLaco" @pointercancel="acabarLaco" @contextmenu.prevent="emit('menu', $event, -1)">
      <div class="fundo" :style="{ height: `${altura}px` }">
        <div v-for="v in visiveis" :key="v.lugar" class="item" role="option" :aria-selected="v.marcado" :class="{ marcado: v.marcado, foco: v.foco, apagado: v.apagado, solta: v.pasta && sobre === v.caminho }" :data-solta="v.pasta && !aba.pasta?.leitura && !aba.pasta?.lixeira && !levando.has(v.caminho) ? v.caminho : undefined" :style="v.estilo" :title="grade ? `${v.dica}\n${v.data}${v.tam ? `\n${v.tam}` : ''}` : undefined"
          @pointerdown="apertar($event, v.i)" @pointerup="soltar($event, v.i)" @dblclick="abrirItens(aba, [v.i])" @contextmenu.prevent.stop="menuDoItem($event, v.i)">
          <template v-if="grade">
            <Miniatura v-if="v.mini" :caminho="v.caminho" :marca="v.marca" :icone="v.icone" :lado="72" /><span v-else class="miniatura-arquivo cheia"><IconeApp :id="v.icone" :tamanho="48" /></span>
            <input v-if="editando(v.inteiro)" v-campo class="nome-novo" type="text" spellcheck="false" maxlength="255" :value="v.nome" :data-ate="semFinal(v.nome, v.pasta).length" @pointerdown.stop @dblclick.stop @keydown.stop @keydown.enter="acabar($event, v.pasta, true)" @keydown.esc="acabar($event, v.pasta, false)" @blur="acabar($event, v.pasta, true)" /><b v-else>{{ v.nome }}</b>
          </template>
          <template v-else>
            <span class="col-nome"><IconeApp :id="v.icone" :tamanho="20" /><input v-if="editando(v.inteiro)" v-campo class="nome-novo" type="text" spellcheck="false" maxlength="255" :value="v.nome" :data-ate="semFinal(v.nome, v.pasta).length" @pointerdown.stop @dblclick.stop @keydown.stop @keydown.enter="acabar($event, v.pasta, true)" @keydown.esc="acabar($event, v.pasta, false)" @blur="acabar($event, v.pasta, true)" /><b v-else :title="v.dica">{{ v.nome }}</b><small v-if="v.dentro" :title="v.dentro">{{ v.dentro }}</small><Icone v-if="v.nuvem" nome="clima" :tamanho="13" /></span>
            <span class="col-data">{{ v.data }}</span><span class="col-tipo">{{ v.pasta ? "Pasta" : tipos[v.final] }}</span><span class="col-tamanho">{{ v.tam }}</span>
          </template>
        </div>
        <i v-if="laco" class="laco" :style="{ left: `${laco.x}px`, top: `${laco.y}px`, width: `${laco.l}px`, height: `${laco.a}px` }" />
      </div>
    </div>
  </div>
</template>

<style>
.itens { position: relative; display: flex; flex-direction: column; min-width: 0; height: 100% }
.itens .cabecalho, .itens:not(.em-grade) .item { display: grid; grid-template-columns: minmax(0, 640px) 138px 176px 88px; align-items: center; column-gap: 12px }
.itens .cabecalho { flex: none; height: 30px; margin: 0 12px 0 6px; padding: 0 10px; font-size: var(--letra-2); color: var(--texto-2) }
.itens.em-grade .cabecalho { display: flex; gap: 2px }
.itens .cabecalho button { display: flex; align-items: center; justify-content: flex-start; gap: 4px; width: auto; height: 24px; margin-left: -8px; padding: 0 8px; border-radius: calc(var(--raio-campo) / 2); background: none; box-shadow: none }
.itens.em-grade .cabecalho button { margin: 0 }
.itens .cabecalho button:hover { background: var(--campo) }
.itens .cabecalho [aria-pressed="true"] { color: var(--texto) }
.itens:not(.em-grade) .cabecalho .col-tamanho { flex-direction: row-reverse; margin: 0 -8px 0 0 }
.rolo-itens { flex: 1; min-height: 0; overflow: hidden scroll; outline: 0; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.itens .fundo { position: relative }
.itens .item { position: absolute; top: 0; left: 0; contain: layout style }
.itens .item b { min-width: 0; overflow: hidden; font-weight: 400 }
.itens:not(.em-grade) .item { right: 0; height: 30px; margin: 0 6px; padding: 0 10px; border-radius: calc(var(--raio-campo) / 2) }
.itens:not(.em-grade) .item > span { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--texto-2) }
.itens .item .col-nome { display: flex; align-items: center; gap: 10px }
.itens .item .col-nome small { flex: 1 1 0; min-width: 60px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--texto-2); opacity: 0.8 }
.itens .item .col-nome > svg { flex: none; opacity: 0.7 }
.itens .item .col-nome b { white-space: nowrap; text-overflow: ellipsis; color: var(--texto) }
.itens .item .col-tamanho { text-align: right; font-variant-numeric: tabular-nums }
.itens.em-grade .item { display: flex; flex-direction: column; align-items: center; gap: 6px; height: 124px; padding: 8px 6px 0; border-radius: var(--raio-campo) }
.itens.em-grade .cheia { width: 72px; height: 72px }
.itens.em-grade .item b { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; width: 100%; font-size: var(--letra-2); line-height: 15px; text-align: center; overflow-wrap: anywhere }
.itens .nome-novo { flex: 1; min-width: 0; width: 100%; height: 24px; padding: 0 6px; border: 0; outline: 0; border-radius: calc(var(--raio-campo) / 2); font: inherit; color: var(--texto); background: var(--menu-fundo); box-shadow: inset 0 0 0 1.5px var(--ligado); user-select: text }
.itens.em-grade .nome-novo { flex: none; font-size: var(--letra-2); text-align: center }
.itens .rolo-itens.solta { background: none !important; border-radius: var(--raio-campo) }
.itens .item:hover { background: var(--campo) }
.itens .item.marcado { background: var(--botao-foco) }
.itens .item.marcado > span { color: var(--texto) }
.itens .rolo-itens:focus-visible .item.foco { box-shadow: inset 0 0 0 1px var(--ligado) }
.itens .item.apagado > * { opacity: 0.55 }
.itens .laco { position: absolute; border: 1px solid var(--ligado); border-radius: 3px; background: var(--campo); pointer-events: none }
@container painel (max-width: 560px) { .itens .cabecalho, .itens:not(.em-grade) .item { grid-template-columns: minmax(0, 640px) 138px 88px } .itens:not(.em-grade) .col-tipo { display: none } }
</style>
