<script setup lang="ts">
// Win + V. A janela fica pronta e escondida; quem manda aparecer, some e cola é o Rust (`copiados/mod.rs`).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { usarPainel } from "../cartoes";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { configAbrir, copiadosApagar, copiadosFixar, copiadosLer, copiadosLevar, copiadosLimpar, copiadosPronto, copiadosTexto, copiadosUsar, fecharJanela, mostrarJanela, ouvir } from "../ponte";
import Figura from "./Figura.vue";
import { cor, faz, filtrar, iconeDe, link, nomeDe, resumo, type Copiado, type Filtro } from "./lista";

const raiz = ref<HTMLElement>(), campo = ref<HTMLInputElement>(), rolo = ref<HTMLElement>();
const medir = usarPainel(raiz, true);
const itens = ref<Copiado[]>([]), busca = ref(""), filtro = ref<Filtro>("tudo"), escolhido = ref(0), vendo = ref(false), inteiro = ref(""), direita = ref(true), agora = ref(Date.now()), erro = ref(""), limpando = ref(false);
const lista = computed(() => filtrar(itens.value, busca.value, filtro.value)), atual = computed<Copiado | undefined>(() => lista.value[escolhido.value]);
const filtros: { id: Filtro; nome: string }[] = [{ id: "tudo", nome: "Tudo" }, { id: "texto", nome: "Textos" }, { id: "imagem", nome: "Imagens" }, { id: "arquivos", nome: "Arquivos" }];

// ---------- abrir e fechar ----------
async function ler() { itens.value = (await copiadosLer()).itens; if (escolhido.value >= lista.value.length) escolhido.value = Math.max(0, lista.value.length - 1); }
const focar = () => { if (!vendo.value) campo.value?.focus(); };
function zerar() { busca.value = ""; filtro.value = "tudo"; escolhido.value = 0; vendo.value = false; limpando.value = false; erro.value = ""; if (rolo.value) rolo.value.scrollTop = 0; }
onMounted(async () => {
  addEventListener("focus", focar);
  ouvir("copiados-mudou", () => void ler());
  ouvir("copiados", async ([abrir, lado]) => {
    zerar();
    if (!abrir) return;
    direita.value = lado; agora.value = Date.now();
    await ler().catch((e) => (erro.value = String(e)));
    await nextTick(); await medir(); await mostrarJanela(); focar();
  });
  await ler().catch(() => {});
  void copiadosPronto();
});
onBeforeUnmount(() => removeEventListener("focus", focar));
watch([busca, filtro], () => { escolhido.value = 0; limpando.value = false; if (rolo.value) rolo.value.scrollTop = 0; });

// ---------- agir ----------
const tentar = (p: Promise<unknown>) => p.catch((e) => { erro.value = String(e); });
const usar = (i: Copiado, simples = false) => tentar(copiadosUsar(i.id, simples, true));
const soCopiar = (i: Copiado) => tentar(copiadosUsar(i.id, false, false));
const fixar = (i: Copiado) => tentar(copiadosFixar(i.id, !i.fixo));
async function apagar(i: Copiado) { await tentar(copiadosApagar(i.id)); focar(); }
/** O segundo clique é o que limpa. */
async function limpar() { if (!limpando.value) { limpando.value = true; return; } limpando.value = false; await tentar(copiadosLimpar()); focar(); }

// ---------- ver grande ----------
watch([vendo, atual], async ([v, i]) => {
  inteiro.value = "";
  if (v && !i) { vendo.value = false; return; }
  await nextTick(); void medir();
  if (!v || !i || i.tipo !== "texto") return;
  const t = await copiadosTexto(i.id).catch(() => i.texto);
  // Texto enorme trava a tela, e ninguém lê mais que isto aqui.
  if (atual.value?.id === i.id) inteiro.value = t.length > 200000 ? `${t.slice(0, 200000)}\n\n(continua)` : t;
});
const arquivos = computed(() => (atual.value?.tipo === "arquivos" ? atual.value.texto.split("\n") : []));

// ---------- arrastar para fora ----------
let arraste: { i: Copiado; x: number; y: number } | null = null, levou = false;
function pegar(e: PointerEvent, i: Copiado) { levou = false; if (!e.button && i.tipo !== "texto") arraste = { i, x: e.clientX, y: e.clientY }; }
function mover(e: PointerEvent) {
  if (!arraste || !(e.buttons & 1)) { arraste = null; return; }
  if (Math.hypot(e.clientX - arraste.x, e.clientY - arraste.y) < 8) return;
  const { i } = arraste; arraste = null; levou = true;
  void tentar(copiadosLevar(i.id));
}
function clicar(e: MouseEvent, n: number, i: Copiado) { if (levou) { levou = false; return; } escolhido.value = n; void usar(i, e.shiftKey); }

// ---------- teclado ----------
function andar(quanto: number) {
  if (!lista.value.length) return;
  escolhido.value = Math.min(lista.value.length - 1, Math.max(0, escolhido.value + quanto));
  void nextTick(() => rolo.value?.querySelector(".escolhido")?.scrollIntoView({ block: "nearest" }));
}
function tecla(e: KeyboardEvent) {
  const i = atual.value, noBotao = e.target instanceof HTMLButtonElement;
  const feito = () => { e.preventDefault(); e.stopPropagation(); };
  if (e.key === "Escape" && vendo.value) { vendo.value = false; feito(); void nextTick(focar); return; }
  if (e.key === "ArrowDown" || e.key === "ArrowUp") { andar(e.key === "ArrowDown" ? 1 : -1); feito(); return; }
  if (e.key === "PageDown" || e.key === "PageUp") { andar(e.key === "PageDown" ? 6 : -6); feito(); return; }
  if (e.key === "Tab") { const n = filtros.findIndex((f) => f.id === filtro.value); filtro.value = filtros[(n + (e.shiftKey ? filtros.length - 1 : 1)) % filtros.length].id; feito(); focar(); return; }
  if (!i || noBotao && (e.key === "Enter" || e.key === " ")) return;
  // Espaço no meio da busca é da busca.
  if (e.key === " " && (vendo.value || !busca.value)) { feito(); if (!e.repeat) { vendo.value = !vendo.value; if (!vendo.value) void nextTick(focar); } return; }
  if (e.key === "Enter") { feito(); if (!e.repeat) void (e.ctrlKey ? soCopiar(i) : usar(i, e.shiftKey)); return; }
  if (e.key === "Delete" && (vendo.value || !busca.value || campo.value?.selectionStart === busca.value.length)) { feito(); void apagar(i); return; }
  if (e.ctrlKey && e.key.toLowerCase() === "p") { feito(); void fixar(i); }
}
const vazio = computed(() => (busca.value.trim() ? "Nada com esse nome." : filtro.value !== "tudo" ? "Nada deste tipo ainda." : "O que você copiar aparece aqui."));
</script>

<template>
  <div ref="raiz" class="copiados" :class="{ inverso: !direita }" @keydown="tecla" @contextmenu.prevent>
    <article class="placa lista-copiados" data-cartao>
      <label class="campo-busca"><Icone nome="busca" :tamanho="16" /><input ref="campo" v-model="busca" type="text" spellcheck="false" maxlength="120" placeholder="Procurar no que copiei" aria-label="Procurar no que copiei" /></label>
      <nav role="radiogroup" aria-label="Mostrar"><button v-for="f in filtros" :key="f.id" role="radio" tabindex="-1" :aria-checked="f.id === filtro" @click="filtro = f.id; focar()">{{ f.nome }}</button></nav>
      <div ref="rolo" class="rolo" role="listbox" aria-label="Copiados">
        <div v-for="(i, n) in lista" :key="i.id" class="copiado" :class="{ escolhido: n === escolhido }" role="option" :aria-selected="n === escolhido" @click="clicar($event, n, i)" @pointerdown="pegar($event, i)" @pointermove="mover" @contextmenu.prevent="escolhido = n; vendo = true">
          <Figura v-if="i.tipo === 'imagem'" :id="i.id" :nome="`Imagem ${i.largura} por ${i.altura}`" />
          <div v-else-if="i.tipo === 'arquivos'" class="arquivos"><IconeApp :id="iconeDe(i.texto.split('\n')[0])" :tamanho="26" /><span><b>{{ nomeDe(i.texto.split("\n")[0]) }}</b><small>{{ i.quantos > 1 ? `e mais ${i.quantos - 1}` : i.texto }}</small></span></div>
          <p v-else :class="{ endereco: link(i.texto) }"><i v-if="cor(i.texto)" class="cor" :style="{ background: cor(i.texto) }" />{{ resumo(i.texto) }}</p>
          <footer><IconeApp v-if="i.app" :id="i.app" :tamanho="14" /><small>{{ [i.nomeApp, faz(i.quando, agora)].filter(Boolean).join(", ") }}</small>
            <button tabindex="-1" :class="{ preso: i.fixo }" :aria-label="i.fixo ? 'Desafixar' : 'Fixar'" :title="i.fixo ? 'Desafixar (Ctrl + P)' : 'Fixar (Ctrl + P)'" @click.stop="fixar(i)"><Icone nome="fixar" :tamanho="13" /></button>
            <button tabindex="-1" aria-label="Apagar" title="Apagar (Delete)" @click.stop="apagar(i)"><Icone nome="lixeira" :tamanho="13" /></button>
          </footer>
        </div>
        <p v-if="!lista.length" class="fraco">{{ vazio }}</p>
      </div>
      <footer class="rodape"><small>{{ erro || "Enter cola, Shift + Enter sem formatação, Espaço mostra" }}</small><button tabindex="-1" class="com-nome" :disabled="!itens.some((i) => !i.fixo)" title="Os fixados ficam" @click="limpar">{{ limpando ? "Limpar tudo?" : "Limpar" }}</button><button tabindex="-1" aria-label="Configurações" title="Configurações" @click="configAbrir(); fecharJanela()"><Icone nome="engrenagem" /></button></footer>
    </article>

    <article v-if="vendo && atual" class="placa ver-copiado" data-cartao>
      <header><b>{{ atual.tipo === "imagem" ? `${atual.largura} × ${atual.altura}` : atual.tipo === "arquivos" ? (atual.quantos > 1 ? `${atual.quantos} arquivos` : "1 arquivo") : `${atual.quantos.toLocaleString("pt-BR")} ${atual.quantos === 1 ? "letra" : "letras"}` }}</b>
        <button v-if="atual.tipo === 'texto'" class="com-nome" @click="usar(atual, true)">Colar sem formatação</button><button class="com-nome" @click="usar(atual)">Colar</button><button aria-label="Fechar" title="Fechar (Espaço)" @click="vendo = false; focar()"><Icone nome="fechar" :tamanho="12" /></button></header>
      <Figura v-if="atual.tipo === 'imagem'" :id="atual.id" :key="atual.id" inteira :nome="`Imagem ${atual.largura} por ${atual.altura}`" @pointerdown="pegar($event, atual)" @pointermove="mover" />
      <ul v-else-if="atual.tipo === 'arquivos'"><li v-for="a in arquivos" :key="a" :title="a"><IconeApp :id="iconeDe(a)" :tamanho="24" /><span>{{ nomeDe(a) }}<small>{{ a.slice(0, a.lastIndexOf("\\")) }}</small></span></li></ul>
      <pre v-else>{{ inteiro || atual.texto }}</pre>
    </article>
  </div>
</template>

<style>
.copiados { display: flex; gap: 12px; height: 100%; font-size: var(--letra); text-shadow: var(--sombra-texto) }
.copiados.inverso { flex-direction: row-reverse }
.copiados .placa { position: relative; display: flex; flex-direction: column; height: 100%; border-radius: var(--raio-painel); --placa: var(--placa-cheia) }
.lista-copiados { flex: 0 0 380px }
.ver-copiado { flex: 1; min-width: 0; padding: 12px 14px 14px; gap: 10px }
.copiados .campo-busca { display: flex; flex: none; align-items: center; gap: 10px; height: 38px; margin: 12px 12px 0; padding: 0 12px; background: var(--campo); border-radius: var(--raio-campo) }
.copiados .campo-busca input:focus-visible { outline: 0 }
.copiados nav { display: flex; flex: none; gap: 4px; padding: 8px 12px 4px }
.copiados nav button { flex: 1; width: auto; height: 26px; font-size: var(--letra-2); border-radius: calc(var(--raio-campo) - 4px); background: none }
.copiados nav button:hover { background: var(--botao-foco) }
.copiados nav [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.copiados .rolo { padding: 4px 12px 12px }
.copiado { position: relative; padding: 9px 10px 6px; border-radius: var(--raio-campo); cursor: pointer; content-visibility: auto; contain-intrinsic-size: auto 74px }
.copiado + .copiado { margin-top: 4px }
.copiado:hover { background: var(--campo) }
.copiado.escolhido { background: var(--botao); box-shadow: inset 0 0 0 1px var(--separador) }
.copiado p { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; white-space: pre-wrap; line-height: 17px; overflow-wrap: anywhere }
.copiado .endereco { text-decoration: underline; text-decoration-color: var(--apagado); text-underline-offset: 3px; -webkit-line-clamp: 2; line-clamp: 2 }
.copiado .cor { display: inline-block; width: 13px; height: 13px; margin-right: 7px; vertical-align: -2px; border-radius: 4px; box-shadow: inset 0 0 0 1px var(--separador) }
.copiado .arquivos { display: flex; align-items: center; gap: 10px }
.copiado .arquivos > span:last-child { min-width: 0 }
.copiado .arquivos :is(b, small) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.copiado small { font-size: var(--letra-2); color: var(--texto-2) }
.copiado footer { display: flex; align-items: center; gap: 6px; height: 24px; margin-top: 3px }
.copiado footer small { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.copiado footer button { width: 24px; height: 24px; background: none; opacity: 0 }
.copiado:is(:hover, .escolhido) footer button, .copiado footer .preso { opacity: 1 }
.copiado footer button:hover { background: var(--botao-foco) }
.copiado .preso { color: var(--ligado) }
.copiados .rolo > .fraco { padding: 28px 10px; text-align: center; color: var(--texto-2) }
.copiados .rodape { display: flex; flex: none; align-items: center; gap: 6px; height: 44px; padding: 0 10px 0 16px; border-top: 1px solid var(--separador) }
.copiados .rodape small { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
.copiados .com-nome { flex: none; width: auto; height: 28px; padding: 0 12px; border-radius: calc(var(--raio-campo) - 2px) }
.ver-copiado header { display: flex; flex: none; align-items: center; gap: 6px }
.ver-copiado header b { flex: 1; font-weight: 600 }
.ver-copiado > :is(pre, ul) { flex: 1; min-height: 0; padding: 12px; overflow: auto; border-radius: var(--raio-campo); background: var(--campo); scrollbar-width: thin; scrollbar-color: var(--apagado) transparent; text-shadow: none }
.ver-copiado pre { margin: 0; font: 13px/19px "Cascadia Mono", Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; cursor: text }
.ver-copiado ul { list-style: none; margin: 0 }
.ver-copiado li { display: flex; align-items: center; gap: 10px; height: 42px }
.ver-copiado li > span:last-child { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.ver-copiado li small { display: block; overflow: hidden; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
</style>
