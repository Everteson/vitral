<script setup lang="ts">
// Dock: Iniciar, busca, os apps fixados e os abertos. Quem sabe quando ele aparece é o Rust (`dock.rs`).
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { animarVidro, estiloDe } from "../cartoes";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import ImagemApp from "../ImagemApp.vue";
import { indicadores } from "../indicadores";
import { icones, pedirIcone } from "../icones";
import { bandejaClicar, bandejaLer, dockAgir, dockDaLista, dockIcones, dockLer, dockLista, dockLugares, dockMiniaturas, dockPrevia, dockSegurar, dockSoltar, iconeTrocar, iconeVoltar, iniciarAlternar, mostrarJanela, ouvir, ouvirArrasto, painelAlternar, paginaAbrir, somMudar, topoLer, type EstadoTopo, type IconeBandeja, type ItemDock, type LinhaDoApp } from "../ponte";
import { suave } from "../suave";
import { tema } from "../temas";

const GROSSO = 52, VAO = 8, PASSO = 48;
/** Nas outras telas vai só o dock: a bandeja, a rede, o som e a hora moram na principal. */
const principal = location.hash === "#dock";
const itens = ref<ItemDock[]>([]), visivel = ref(false);
const bandeja = ref<IconeBandeja[]>([]), canto = ref(false), bandejaTam = ref({ w: 100, h: 36 }), grupo = ref<HTMLElement>(), grade = ref<HTMLElement>();
const tela = ref({ w: innerWidth, h: innerHeight }), comprido = ref(200), balaoTam = ref({ w: 100, h: 28 });
const pilula = ref<HTMLElement>(), lista = ref<HTMLElement>(), balao = ref<HTMLElement>();

/** Navegador e editor já trazem a própria "Nova janela" nas tarefas. */
const temNovaJanela = computed(() => !!doAberto.value?.janelas.length && tarefas.value.some((l) => /^(nova janela|new window)$/i.test(l.nome)));
/** Os recentes e as tarefas do app do menu. Com eles a lista de janelas dá lugar: ela já está no clique. */
const linhas = ref<LinhaDoApp[]>([]);
/** O balão em cima do ícone: o nome do app, as janelas dele, ao vivo ou em lista, ou o menu do botão direito. */
const aberto = ref<{ id: string; tipo: "dica" | "previa" | "janelas" | "menu"; nome: string; x: number; y: number; daBandeja?: boolean } | null>(null);
const assentado = ref(false);
const doAberto = computed(() => itens.value.find((i) => i.id === aberto.value?.id));
const prender = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));

/** Os dos apps e, no fim, rede, som e bateria. */
const estado = ref<EstadoTopo>(), todos = computed(() => [...bandeja.value, ...indicadores(estado.value)]);
/** O programa, e o número quando ele tem mais de um ícone: o `id` muda a cada vez que o app abre. */
const chaves = computed(() => { const n = new Map<string, number>(); return new Map(todos.value.map((i) => { const k = (n.get(i.app) ?? 0) + 1; n.set(i.app, k); return [i.id, k > 1 ? `${i.app}:${k}` : i.app] as const; })); });
/** Enquanto a pessoa arrasta, vale a ordem da mão dela. */
const ordemAgora = ref<string[] | null>(null);
const daBandeja = computed(() => {
  const { escondidos, ordem } = config.value.bandeja, o = ordemAgora.value ?? ordem, lugarDe = (i: IconeBandeja) => { const n = o.indexOf(chaves.value.get(i.id)!); return n < 0 ? o.length : n; };
  return todos.value.filter((i) => !escondidos.includes(i.app)).sort((a, b) => lugarDe(a) - lugarDe(b));
});
/** Nas laterais ele fica em pé. Desligado, sobra a bandeja, que mora embaixo. */
const lado = computed(() => (config.value.dock.ligado ? config.value.dock.lado : "baixo"));
const emPe = computed(() => lado.value !== "baixo");
/** Separado para o vidro só andar quando ela surge ou some, e não a cada ícone que muda. */
const temBandeja = computed(() => principal && config.value.bandeja.ligada && (config.value.bandeja.hora || daBandeja.value.length > 0));
/** O lugar do dock e da bandeja quando estão à vista. A bandeja divide a beirada com ele e nunca passa por baixo. */
const lugar = computed(() => {
  const { w, h } = tela.value, b = bandejaTam.value, c = comprido.value, { ligado, alinhar } = config.value.dock;
  const alinhado = (total: number, inicio: number, fim: number) => Math.round(alinhar === "inicio" ? inicio : alinhar === "fim" ? total - fim - c : prender((total - c) / 2, inicio, Math.max(inicio, total - fim - c)));
  if (emPe.value) {
    const x = (larg: number) => (lado.value === "esquerda" ? VAO : w - VAO - larg), y = h - VAO - b.h;
    // Em cima, desce o bastante para não ficar debaixo da barra de cima.
    return { dock: { x: x(GROSSO), y: alinhado(h, 56, temBandeja.value ? VAO * 2 + b.h : 12), w: GROSSO, h: c }, bandeja: { x: x(b.w), y, w: b.w, h: b.h }, sobra: w - VAO * 2 };
  }
  const x = alinhado(w, 12, 12), noFim = ligado && alinhar === "fim", fim = noFim ? x - VAO : w - 12;
  return { dock: { x, y: h - VAO - GROSSO, w: c, h: GROSSO }, bandeja: { x: fim - b.w, y: h - VAO - b.h, w: b.w, h: b.h }, sobra: Math.max(150, noFim || !ligado ? fim - 12 : fim - x - c - VAO * 2) };
});
/** Para a janela que escorre saber aonde ir: o lugar de cada ícone com o dock à vista, mesmo que ele esteja andando ou escondido. */
let contando = 0;
function contarIcones() {
  const p = pilula.value, l = lista.value, { dock: d } = lugar.value;
  if (!p || !l || !config.value.dock.ligado) return void dockIcones([]);
  const caixa = p.getBoundingClientRect(), v = [...l.querySelectorAll<HTMLElement>("button")];
  void dockIcones(itens.value.flatMap((i) => { const e = v.find((b) => b.getAttribute("aria-label") === i.nome); if (!e || !i.janelas.length) return []; const r = e.getBoundingClientRect(); return [[i.janelas.map((j) => j.h), [d.x + r.x - caixa.x, d.y + r.y - caixa.y, r.width, r.height]] as [number[], [number, number, number, number]]]; }));
}
/** O ícone que acabou de receber uma janela dá um pulo. */
const batendo = ref("");
ouvir("dock-bate", (h) => { const i = itens.value.find((x) => x.janelas.some((j) => j.h === h)); if (!i) return; batendo.value = ""; void nextTick(() => { batendo.value = i.id; window.setTimeout(() => (batendo.value = ""), 650); }); });
const mostra = computed(() => ({ dock: visivel.value && config.value.dock.ligado, bandeja: canto.value && temBandeja.value }));
/** Escondido, sai pela beirada em que está. */
const sair = <T extends { x: number; y: number; w: number }>(c: T): T => (lado.value === "baixo" ? { ...c, y: tela.value.h + 4 } : { ...c, x: lado.value === "esquerda" ? -c.w - 4 : tela.value.w + 4 });
const cartoes = computed(() => {
  const { w, h } = tela.value, r = tema.value.raioPainel, { dock, bandeja: ban } = lugar.value, a = aberto.value;
  const v = [{ ...(mostra.value.dock ? dock : sair(dock)), r }, { ...(mostra.value.bandeja ? ban : sair(ban)), r: Math.min(r, tema.value.raioFechada) }];
  if (a && (a.daBandeja ? mostra.value.bandeja : a.id && mostra.value.dock)) {
    const b = balaoTam.value, deLado = emPe.value && !a.daBandeja;
    const x = deLado ? (lado.value === "esquerda" ? dock.x + GROSSO + VAO : dock.x - VAO - b.w) : prender(a.x - b.w / 2, 4, w - b.w - 4), y = deLado ? prender(a.y - b.h / 2, 4, h - b.h - 4) : (a.daBandeja ? ban : dock).y - VAO - b.h;
    v.push({ x: Math.round(x), y: Math.round(y), w: b.w, h: b.h, r: Math.min(r, b.h / 2) });
  }
  return v;
});
watch(() => { const { dock: d, bandeja: b } = lugar.value; return [config.value.dock.ligado ? [d.x, d.y, d.w, d.h] : null, temBandeja.value ? [b.x, b.y, b.w, b.h] : null] as Parameters<typeof dockLugares>; }, (v, antes) => { if (JSON.stringify(v) !== JSON.stringify(antes)) void dockLugares(...v); }, { immediate: true });
watch(() => !!aberto.value, (v) => { assentado.value = false; if (v) requestAnimationFrame(() => requestAnimationFrame(() => (assentado.value = true))); });
animarVidro(cartoes);

const medir = () => {
  const p = pilula.value, g = grupo.value;
  if (p) comprido.value = emPe.value ? Math.min(tela.value.h - 24, p.offsetHeight) : Math.min(tela.value.w - 24, p.offsetWidth);
  if (g && (g.offsetWidth !== bandejaTam.value.w || g.offsetHeight !== bandejaTam.value.h)) bandejaTam.value = { w: g.offsetWidth, h: g.offsetHeight };
};
const medida = new ResizeObserver(medir);
watch(emPe, medir, { flush: "post" });
const medirTela = () => (tela.value = { w: innerWidth, h: innerHeight });
function receber(l: ItemDock[]) {
  if (arraste || vindo.value >= 0) return;
  itens.value = l;
  for (const i of l) void pedirIcone(i.id);
  for (const i of l) if (i.janelas.length) abrindo.delete(i.id);
}
async function reler() { const [l, v, c] = await dockLer(); receber(l); visivel.value = v; canto.value = c; }
onMounted(async () => {
  for (const e of [pilula.value, grupo.value]) if (e) medida.observe(e);
  addEventListener("resize", medirTela);
  ouvir("dock-itens", receber);
  ouvir("dock-visivel", ([v, c]) => { visivel.value = v; canto.value = c; if (!v && !c) fechar(); });
  ouvir("bandeja", (l) => (bandeja.value = l));
  ouvirArrasto(deFora);
  if (principal) [bandeja.value] = await Promise.all([bandejaLer().catch(() => []), lerEstado()]);
  await reler(); await nextTick();
  void mostrarJanela();
});
onBeforeUnmount(() => { medida.disconnect(); removeEventListener("resize", medirTela); clearTimeout(tempo); clearInterval(bate); });

// Depois que os ícones param de trocar de lugar.
watch([itens, lugar, () => config.value.dock.ligado], () => { clearTimeout(contando); contando = window.setTimeout(contarIcones, 260); }, { immediate: true });

// ---------- balão ----------
let tempo = 0;
const centro = (e: Event) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
function depois(ms: number, f: () => void) { clearTimeout(tempo); tempo = window.setTimeout(f, ms); }
function fechar() { clearTimeout(tempo); vezPrevia++; aberto.value = null; void dockSegurar(false); }
/** Some sozinho quando o mouse sai. Os outros dois esperam um clique. */
const passageiro = () => !aberto.value || aberto.value.tipo === "dica" || aberto.value.tipo === "previa";
function dica(e: Event, id: string, nome: string, daBandeja = false) {
  if (arraste || !passageiro()) return clearTimeout(tempo);
  const novo = { id, nome, tipo: "dica" as const, ...centro(e), daBandeja };
  vezPrevia++;
  if (aberto.value) { clearTimeout(tempo); if (aberto.value.tipo === "previa") void dockSegurar(false); aberto.value = novo; } else depois(250, () => (aberto.value = novo));
}

// ---------- prévia ----------
/** O bastante para quem só passa o mouse por cima não abrir nada. */
const ALTO = 118, ESPERA = 90;
let vezPrevia = 0, colocando = 0, postas = "[]";
/** Largura dividida pela altura de cada janela. */
const proporcoes = ref<Record<number, number>>({});
/** Quantas cabem na tela. Passou disso, vira a lista com os nomes. */
const cabem = computed(() => (emPe.value ? Math.floor((tela.value.h - 40) / (ALTO + 52)) : Math.floor((tela.value.w - 40) / 210)));
const temPrevia = (i: ItemDock) => config.value.dock.previa && i.janelas.length > 0 && i.janelas.length <= cabem.value;
const larguras = computed(() => (aberto.value?.tipo === "previa" ? doAberto.value?.janelas ?? [] : []).map((j) => Math.round(prender(ALTO * (proporcoes.value[j.h] ?? 1.6), 140, 220))));
async function abrirPrevia(i: ItemDock, onde: { x: number; y: number }) {
  const vez = ++vezPrevia, ids = i.janelas.map((j) => j.h), p = await dockPrevia(ids).catch(() => []);
  if (vez !== vezPrevia || arraste || !passageiro()) return;
  proporcoes.value = Object.fromEntries(ids.map((h, n) => [h, p[n] ?? 1.6]));
  aberto.value = { id: i.id, nome: i.nome, tipo: "previa", ...onde };
  void dockSegurar(true);
}
function sobreApp(e: Event, i: ItemDock) {
  if (!temPrevia(i)) return dica(e, i.id, i.nome);
  if (arraste || !passageiro()) return clearTimeout(tempo);
  const onde = centro(e);
  if (aberto.value) { clearTimeout(tempo); void abrirPrevia(i, onde); } else depois(ESPERA, () => void abrirPrevia(i, onde));
}
/** Quem pinta a janela é o Windows, por cima da tela. A conta usa o lugar final do balão, porque ele ainda pode estar andando. */
function porMiniaturas() {
  const c = cartoes.value[2], dentro = balao.value, js = aberto.value?.tipo === "previa" ? doAberto.value?.janelas ?? [] : [];
  const novas = !c || !dentro ? [] : [...dentro.querySelectorAll<HTMLElement>(".miniatura")].flatMap((e, n) => {
    const j = js[n]; if (!j) return [];
    const p = proporcoes.value[j.h] ?? 1.6, w = Math.min(e.offsetWidth, e.offsetHeight * p), a = w / p;
    return [{ h: j.h, x: c.x + e.offsetLeft + (e.offsetWidth - w) / 2, y: c.y + e.offsetTop + (e.offsetHeight - a) / 2, w, a }];
  });
  const agora = JSON.stringify(novas);
  if (agora === postas) return;
  postas = agora;
  // Passando de um app para o outro o balão ainda está andando: as imagens já entram, e vão com ele.
  const caixa = dentro?.parentElement;
  if (!assentado.value || !novas.length || !c || !caixa) return void dockMiniaturas(novas);
  const r = caixa.getBoundingClientRect(), e = getComputedStyle(caixa);
  void dockMiniaturas(novas, { de: [r.x, r.y, r.width, r.height], ate: [c.x, c.y, c.w, c.h], dura: Math.round(parseFloat(e.transitionDuration) * 1000) || 0, degraus: +(/steps\((\d+)/.exec(e.transitionTimingFunction)?.[1] ?? 0) });
}
// Mede o balão antes de o vidro sair do lugar, para ele não nascer com o tamanho do anterior.
watch([aberto, doAberto, linhas, larguras], () => { const e = balao.value; if (e) { const b = { w: e.offsetWidth, h: e.offsetHeight }; if (b.w !== balaoTam.value.w || b.h !== balaoTam.value.h) balaoTam.value = b; } }, { flush: "post" });
// Uma vez por quadro: abrir mexe em várias medidas seguidas, e só a última vale.
watch([aberto, cartoes, larguras], () => { cancelAnimationFrame(colocando); colocando = requestAnimationFrame(porMiniaturas); }, { flush: "post" });
// Fechou a última janela do app por aqui.
watch(() => aberto.value?.tipo === "previa" && !doAberto.value?.janelas.length, (v) => { if (v) fechar(); });
function fecharJanelaDoApp(h: number) { if (doAberto.value) void dockAgir("fechar", doAberto.value.id, h); }
/** Saiu do dock e do balão: a dica some logo, a prévia dá tempo de chegar nela, e o menu espera a pessoa voltar. */
const saiu = () => depois(aberto.value?.tipo === "dica" || !aberto.value ? 120 : aberto.value.tipo === "previa" ? 350 : 700, fechar);
const voltou = () => clearTimeout(tempo);
const recentes = computed(() => linhas.value.map((l, n) => ({ ...l, n })).filter((l) => !l.tarefa)), tarefas = computed(() => linhas.value.map((l, n) => ({ ...l, n })).filter((l) => l.tarefa));
function daLista(n: number) { const id = aberto.value?.id ?? ""; fechar(); void dockDaLista(id, n).catch(() => 0); }
function abrirMenu(e: Event, i: ItemDock, tipo: "janelas" | "menu") {
  clearTimeout(tempo);
  if (aberto.value?.id === i.id && aberto.value.tipo === tipo) return fechar();
  aberto.value = { id: i.id, nome: i.nome, tipo, ...centro(e) };
  void dockSegurar(true);
  linhas.value = [];
  // A lista entra com o menu já aberto: ela pode demorar um instante, e o resto não espera.
  if (tipo === "menu") void dockLista(i.id).then((l) => { if (aberto.value?.id === i.id && aberto.value.tipo === "menu") linhas.value = l; }, () => 0);
}

/** O nosso menu, que já abre com a busca pronta, ou o do Windows se a pessoa desligou o nosso. */
const abrirIniciar = (qual: "iniciar" | "busca") => (config.value.iniciar.ligado ? iniciarAlternar() : dockAgir(qual, ""));

// ---------- apps ----------
/** Acabou de mandar abrir e a janela ainda não veio. */
const abrindo = reactive(new Set<string>());
function abrirApp(i: ItemDock) { fechar(); if (!i.janelas.length) { abrindo.add(i.id); window.setTimeout(() => abrindo.delete(i.id), 8000); } void dockAgir("abrir", i.id); }
function clicar(e: Event, i: ItemDock) {
  if (arrastou) { arrastou = false; return; }
  if (!i.janelas.length) abrirApp(i);
  else if (i.janelas.length === 1) { fechar(); void dockAgir("alternar", i.id, i.janelas[0].h); }
  else if (temPrevia(i)) { clearTimeout(tempo); void abrirPrevia(i, centro(e)); }
  else abrirMenu(e, i, "janelas");
}
function focar(h: number) { const id = aberto.value?.id ?? ""; fechar(); void dockAgir("focar", id, h); }
function fecharTodas(i: ItemDock) { fechar(); for (const j of i.janelas) void dockAgir("fechar", i.id, j.h); }
const fixos = () => itens.value.filter((i) => i.fixo).map(({ id, nome }) => ({ id, nome }));
function trocarFixo(i: ItemDock) { fechar(); void mudar({ dock: { apps: i.fixo ? fixos().filter((a) => a.id !== i.id) : [...fixos(), { id: i.id, nome: i.nome }] } }); }

// ---------- arrastar ----------
/** A posição ao longo do dock, deitado ou em pé. */
const eixo = (x: number, y: number) => (emPe.value ? y : x);
const casa = (onde: number, ultima: number) => { const r = lista.value!.getBoundingClientRect(); return prender(Math.floor((onde - eixo(r.x, r.y)) / PASSO), 0, ultima); };
let arraste: { id: string; de: number; andou: boolean } | null = null, arrastou = false;
const levando = ref("");
function pegar(e: PointerEvent, i: ItemDock) { if (e.button) return; arrastou = false; arraste = { id: i.id, de: eixo(e.clientX, e.clientY), andou: false }; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
function levar(e: PointerEvent) {
  if (!arraste || !lista.value || (!arraste.andou && Math.abs(eixo(e.clientX, e.clientY) - arraste.de) < 8)) return;
  if (!arraste.andou) { arraste.andou = true; levando.value = arraste.id; fechar(); void dockSegurar(true); }
  const l = [...itens.value], de = l.findIndex((i) => i.id === arraste!.id);
  const para = casa(eixo(e.clientX, e.clientY), l.length - 1);
  if (de >= 0 && de !== para) { l.splice(para, 0, ...l.splice(de, 1)); itens.value = l; }
}
/** Quem foi arrastado fica fixado, no lugar em que soltaram. */
async function soltar() {
  const a = arraste; arraste = null; levando.value = "";
  if (!a?.andou) return;
  arrastou = true; void dockSegurar(false);
  await mudar({ dock: { apps: itens.value.filter((i) => i.fixo || i.id === a.id).map(({ id, nome }) => ({ id, nome })) } });
  window.setTimeout(() => { arrastou = false; void reler(); }, 500);
}

// ---------- arrastar de fora ----------
/** Onde o app que vem da área de trabalho vai cair: os vizinhos se afastam e abrem esse lugar. */
const vindo = ref(-1);
const VAGA = "vaga";
const lugares = computed(() => { const l: (ItemDock | { id: string })[] = [...itens.value]; if (vindo.value >= 0) l.splice(vindo.value, 0, { id: VAGA }); return l; });
const ehApp = (i: ItemDock | { id: string }): i is ItemDock => i.id !== VAGA;
async function deFora(e: { tipo: string; x: number; y: number; caminhos: string[] }) {
  if (!config.value.dock.ligado) return;
  if (e.tipo === "enter" || e.tipo === "over") {
    if (vindo.value < 0) { fechar(); void dockSegurar(true); }
    if (lista.value) vindo.value = casa(eixo(e.x, e.y), itens.value.length);
    return;
  }
  const onde = vindo.value;
  if (e.tipo === "drop" && onde >= 0) {
    const novos = await dockSoltar(e.caminhos).catch(() => []), antes = itens.value.slice(0, onde).filter((i) => i.fixo), depois = itens.value.slice(onde).filter((i) => i.fixo), fora = (i: { id: string }) => !novos.some((n) => n.id === i.id);
    if (novos.length) {
      const apps = [...antes.filter(fora), ...novos, ...depois.filter(fora)].map(({ id, nome }) => ({ id, nome }));
      await mudar({ dock: { apps } });
      // Já desenha no lugar, sem esperar a próxima leitura.
      await Promise.all(novos.map((n) => pedirIcone(n.id)));
      itens.value = [...apps.map((a) => ({ ...a, fixo: true, janelas: itens.value.find((i) => i.id === a.id)?.janelas ?? [] })), ...itens.value.filter((i) => !i.fixo && fora(i))];
    }
  }
  vindo.value = -1; void dockSegurar(false);
  if (e.tipo === "drop") window.setTimeout(reler, 600);
}

// ---------- bandeja ----------
let bate = 0, mexeu = -Infinity;
const hora = ref(""), dia = ref(""), porExtenso = ref("");
function tique() {
  const d = new Date();
  hora.value = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  dia.value = d.toLocaleDateString("pt-BR");
  porExtenso.value = d.toLocaleDateString("pt-BR", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
}
tique();
async function lerEstado() { tique();  const e = await topoLer(false).catch(() => undefined); if (e && performance.now() - mexeu > 900 && JSON.stringify(e) !== JSON.stringify(estado.value)) estado.value = e; }
// Escondida, não lê nada.
watch(() => mostra.value.bandeja, (v) => { clearInterval(bate); if (v) { void lerEstado(); bate = window.setInterval(lerEstado, 2000); } }, { immediate: true });
const mandarVolume = suave((volume: number) => somMudar({ volume, mudo: false }));
/** A roda no som muda o volume, como na barra do Windows. */
function rolar(e: WheelEvent, i: IconeBandeja) {
  const s = estado.value;
  if (i.id !== "som" || s?.volume == null) return;
  mexeu = performance.now();
  estado.value = { ...s, volume: Math.min(1, Math.max(0, s.volume - Math.sign(e.deltaY) * 0.02)), mudo: false };
  if (aberto.value?.id === "som") aberto.value = { ...aberto.value, nome: indicadores(estado.value).find((x) => x.id === "som")!.dica };
  void mandarVolume(estado.value.volume!);
}
function clicarNosso(i: IconeBandeja, botao: "esquerdo" | "direito" | "meio") {
  if (botao === "meio") { if (i.id === "som" && estado.value) { mexeu = performance.now(); estado.value = { ...estado.value, mudo: !estado.value.mudo }; void somMudar({ mudo: estado.value.mudo }); } }
  else if (botao === "direito") void paginaAbrir(i.id === "rede" ? "rede" : i.id === "som" ? "som" : "energia");
  else void painelAlternar(i.id === "bateria" ? "energia" : i.id === "som" && config.value.som.icone ? "mixer" : "rapido", true);
}
let ultimo = { id: "", quando: 0 };
let puxando: { chave: string; x: number; y: number; andou: boolean } | null = null, puxou = false;
const puxado = ref("");
const dicaBandeja = (e: Event, i: IconeBandeja) => { if (!puxando) dica(e, i.id, i.dica || i.app, true); };
function pegarIcone(e: PointerEvent, i: IconeBandeja) { if (e.button) return; puxou = false; puxando = { chave: chaves.value.get(i.id)!, x: e.clientX, y: e.clientY, andou: false }; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
function levarIcone(e: PointerEvent) {
  const p = puxando, g = grade.value;
  if (!p || !g || (!p.andou && Math.hypot(e.clientX - p.x, e.clientY - p.y) < 6)) return;
  if (!p.andou) { p.andou = true; puxado.value = p.chave; fechar(); void dockSegurar(true); }
  // Os ícones ficam numa grade de 30 por 28.
  const r = g.getBoundingClientRect(), colunas = Math.max(1, Math.floor(r.width / 30)), l = daBandeja.value.map((i) => chaves.value.get(i.id)!);
  const para = prender(prender(Math.floor((e.clientY - r.y) / 28), 0, 99) * colunas + prender(Math.floor((e.clientX - r.x) / 30), 0, colunas - 1), 0, l.length - 1), de = l.indexOf(p.chave);
  if (de >= 0 && de !== para) { l.splice(para, 0, ...l.splice(de, 1)); ordemAgora.value = l; }
}
async function soltarIcone() {
  const p = puxando; puxando = null; puxado.value = "";
  if (!p?.andou) return;
  puxou = true; void dockSegurar(false);
  if (ordemAgora.value) {
    // Quem está fechado agora guarda o lugar: volta depois do mesmo vizinho.
    const nova = [...ordemAgora.value], velha = config.value.bandeja.ordem;
    velha.forEach((k, n) => { if (!nova.includes(k)) nova.splice(n ? nova.indexOf(velha[n - 1]) + 1 : 0, 0, k); });
    await mudar({ bandeja: { ordem: nova } });
    ordemAgora.value = null;
  }
  window.setTimeout(() => (puxou = false), 100);
}
const trocarIcone = (id: string) => { fechar(); void iconeTrocar(id); }, voltarIcone = (id: string) => { fechar(); void iconeVoltar(id); };
function clicarBandeja(e: MouseEvent, i: IconeBandeja, botao: "esquerdo" | "direito" | "meio") {
  if (puxou) { puxou = false; return; }
  if (i.icone) { fechar(); return clicarNosso(i, botao); }
  fechar();
  const duplo = botao === "esquerdo" && ultimo.id === i.id && e.timeStamp - ultimo.quando < 400;
  ultimo = { id: duplo ? "" : i.id, quando: e.timeStamp };
  void bandejaClicar(i.id, duplo ? "duplo" : botao);
}
</script>

<template>
  <main class="dock" :inert="!visivel && !canto" @contextmenu.prevent>
    <section class="placa anda" :style="estiloDe(cartoes[0])" @mouseenter="voltou" @mouseleave="saiu">
      <div ref="pilula" class="pilula" :class="emPe && ['em-pe', lado]">
        <button aria-label="Iniciar" @mouseenter="dica($event, 'iniciar', 'Iniciar')" @click="fechar(); abrirIniciar('iniciar')"><Icone nome="janelas" :tamanho="24" /></button>
        <button aria-label="Pesquisar" @mouseenter="dica($event, 'busca', 'Pesquisar')" @click="fechar(); abrirIniciar('busca')"><Icone nome="busca" :tamanho="24" /></button>
        <i v-if="lugares.length" class="risco" />
        <div ref="lista" class="apps-dock">
          <TransitionGroup name="troca">
            <template v-for="i in lugares" :key="i.id"><span v-if="!ehApp(i)" class="vaga" />
            <button v-else :aria-label="i.nome" :class="{ ativo: i.janelas.some((j) => j.ativa), abrindo: abrindo.has(i.id), levando: levando === i.id, bate: batendo === i.id }" @mouseenter="sobreApp($event, i)" @click="clicar($event, i)" @auxclick.prevent="$event.button === 1 && abrirApp(i)" @contextmenu.prevent="abrirMenu($event, i, 'menu')" @pointerdown="pegar($event, i)" @pointermove="levar" @pointerup="soltar" @pointercancel="soltar">
              <ImagemApp v-if="icones.get(i.id)" :src="icones.get(i.id)" :tamanho="32" /><Icone v-else nome="app" :tamanho="24" />
              <span v-if="i.janelas.length" class="aberta" :class="{ varias: i.janelas.length > 1 }" />
            </button></template>
          </TransitionGroup>
        </div>
      </div>
    </section>

    <section class="placa anda" :style="estiloDe(cartoes[1])" :inert="!mostra.bandeja" @mouseenter="voltou" @mouseleave="saiu">
      <div ref="grupo" class="bandeja">
        <div ref="grade" class="icones-bandeja" :style="{ maxWidth: `${lugar.sobra - (config.bandeja.hora ? 112 : 16)}px` }"><TransitionGroup name="troca">
          <button v-for="i in daBandeja" :key="i.id" :aria-label="i.dica || i.app" :class="{ levando: puxado === chaves.get(i.id) }" @mouseenter="dicaBandeja($event, i)" @click="clicarBandeja($event, i, 'esquerdo')" @contextmenu.prevent="clicarBandeja($event, i, 'direito')" @auxclick.prevent="$event.button === 1 && clicarBandeja($event, i, 'meio')" @wheel.prevent="rolar($event, i)" @pointerdown="pegarIcone($event, i)" @pointermove="levarIcone" @pointerup="soltarIcone" @pointercancel="soltarIcone"><Icone v-if="i.icone" :nome="i.icone" :tamanho="16" /><ImagemApp v-else :src="i.imagem" :tamanho="18" /></button>
        </TransitionGroup></div>
        <i v-if="config.bandeja.hora && daBandeja.length" class="risco" />
        <button v-if="config.bandeja.hora" class="data-hora" :aria-label="`${hora}, ${porExtenso}`" @mouseenter="dica($event, 'hora', porExtenso, true)" @click="fechar(); painelAlternar('agenda', true)" @contextmenu.prevent="fechar(); paginaAbrir('hora')"><b>{{ hora }}</b><span>{{ dia }}</span></button>
      </div>
    </section>

    <aside v-if="aberto && cartoes[2]" class="placa balao" :class="{ anda: assentado, 'em-pe-balao': emPe && !aberto.daBandeja }" :style="estiloDe(cartoes[2])" @mouseenter="voltou" @mouseleave="saiu">
      <div ref="balao" :class="aberto.tipo">
        <span v-if="aberto.tipo === 'dica'">{{ aberto.nome }}</span>
        <template v-else-if="aberto.tipo === 'previa'">
          <article v-for="(j, n) in doAberto?.janelas" :key="j.h" :class="{ ativa: j.ativa }" :style="{ width: `${larguras[n] + 16}px` }" @auxclick.prevent="$event.button === 1 && fecharJanelaDoApp(j.h)">
            <header><IconeApp :id="aberto.id" :tamanho="16" /><b :title="j.titulo">{{ j.titulo }}</b><button class="x" :aria-label="`Fechar ${j.titulo}`" @click="fecharJanelaDoApp(j.h)"><Icone nome="fechar" :tamanho="11" /></button></header>
            <button class="miniatura" :style="{ height: `${ALTO}px` }" :aria-label="j.titulo" @click="focar(j.h)"><IconeApp :id="aberto.id" :tamanho="40" /></button>
          </article>
        </template>
        <template v-else-if="doAberto">
          <h1>{{ aberto.nome }}</h1>
          <ul v-if="doAberto.janelas.length && !linhas.length">
            <li v-for="j in doAberto.janelas" :key="j.h" :class="{ ativa: j.ativa }"><button :title="j.titulo" @click="focar(j.h)">{{ j.titulo }}</button><button class="x" :aria-label="`Fechar ${j.titulo}`" @click="dockAgir('fechar', doAberto.id, j.h)"><Icone nome="fechar" :tamanho="12" /></button></li>
          </ul>
          <template v-if="aberto.tipo === 'menu'">
            <div v-if="recentes.length" class="do-app"><h2>Recentes</h2><button v-for="l in recentes" :key="l.n" :title="l.sobre || l.nome" @click="daLista(l.n)"><IconeApp v-if="l.icone" :id="l.icone" :tamanho="18" /><Icone v-else nome="relogio" /><span>{{ l.nome }}</span></button></div>
            <div v-if="tarefas.length" class="do-app"><button v-for="l in tarefas" :key="l.n" :title="l.sobre || l.nome" @click="daLista(l.n)"><Icone nome="app" /><span>{{ l.nome }}</span></button></div>
            <button v-if="!temNovaJanela" @click="abrirApp(doAberto)"><Icone nome="mais" />{{ doAberto.janelas.length ? "Nova janela" : "Abrir" }}</button>
            <button @click="trocarFixo(doAberto)"><Icone nome="fixar" />{{ doAberto.fixo ? "Tirar do dock" : "Fixar no dock" }}</button>
            <button @click="trocarIcone(doAberto.id)"><Icone nome="lapis" />Trocar o ícone</button>
            <button v-if="icones.get(doAberto.id)?.includes(';proprio')" @click="voltarIcone(doAberto.id)"><Icone nome="desfazer" />Voltar ao ícone original</button>
            <button v-if="doAberto.janelas.length" @click="fecharTodas(doAberto)"><Icone nome="fechar" :tamanho="14" />{{ doAberto.janelas.length > 1 ? `Fechar as ${doAberto.janelas.length} janelas` : "Fechar a janela" }}</button>
          </template>
        </template>
      </div>
    </aside>
  </main>
</template>

<style>
.dock > .placa { font-size: var(--letra); --placa: var(--placa-media) }
.pilula { display: flex; align-items: center; width: max-content; height: 52px; padding: 0 8px }
.pilula.em-pe { flex-direction: column; width: 52px; height: max-content; padding: 8px 0 }
.apps-dock { display: flex }
.em-pe .apps-dock { flex-direction: column }
.bandeja { display: flex; align-items: center; width: max-content; padding: 4px 8px }
.icones-bandeja { display: flex; flex-wrap: wrap }
.bandeja .risco { flex: none; height: 20px; margin: 0 4px }
.bandeja .data-hora { width: auto; padding: 0 6px; font-size: var(--letra-2); line-height: 14px; text-align: right; font-variant-numeric: tabular-nums }
.data-hora :is(b, span) { display: block; white-space: nowrap }
.bandeja button { flex: none; width: 28px; height: 28px; margin: 0 1px; border-radius: var(--raio-chave); background: none; touch-action: none }
.bandeja button:hover { background: var(--botao-foco) }
.bandeja button :is(img, svg) { display: block; margin: auto; pointer-events: none }
.vaga { flex: none; width: 48px; height: 44px }
.vaga::before { content: ""; display: block; width: 36px; height: 36px; margin: 4px auto; border: 2px dashed var(--apagado); border-radius: var(--raio-campo) }
.pilula button { position: relative; flex: none; width: 44px; height: 44px; margin: 0 2px; border-radius: var(--raio-campo); background: none; touch-action: none }
.pilula button:hover { background: var(--botao-foco) }
.pilula .ativo { background: var(--botao) }
.dock .levando { opacity: 0.6 }
.em-pe button { margin: 2px 0 }
.em-pe .vaga { width: 44px; height: 48px }
.em-pe .vaga::before { margin: 6px 4px }
.pilula .risco { height: 24px; margin: 0 6px }
.pilula.em-pe .risco { width: 24px; height: 1px; margin: 6px 0 }
.aberta { position: absolute; bottom: 1px; left: calc(50% - 3px); width: 6px; height: 3px; border-radius: 2px; background: var(--texto-2); transition: width 0.2s var(--curva), left 0.2s var(--curva) }
.aberta.varias { left: calc(50% - 5px); width: 10px }
.ativo .aberta { left: calc(50% - 8px); width: 16px; background: var(--ligado) }
.em-pe .aberta { inset: calc(50% - 3px) auto auto 1px; width: 3px; height: 6px; transition: top 0.2s var(--curva), height 0.2s var(--curva) }
.em-pe .aberta.varias { top: calc(50% - 5px); height: 10px }
.em-pe .ativo .aberta { top: calc(50% - 8px); height: 16px }
.em-pe.direita .aberta { right: 1px; left: auto }
.troca-move { transition: transform 0.22s var(--curva) }
.abrindo :is(img, svg) { animation: abrindo 0.7s ease-in-out infinite alternate }
@keyframes abrindo { to { translate: var(--pulo, 0 -5px) } }
.em-pe.esquerda { --pulo: 5px 0 }
.em-pe.direita { --pulo: -5px 0 }
.bate :is(img, svg) { animation: bate 0.6s cubic-bezier(0.2, 0.9, 0.3, 1) }
[data-base="pixel"] .bate :is(img, svg) { animation-timing-function: steps(6) }
@keyframes bate { 22% { transform: scale(1.24, 0.76) translateY(4px) } 48% { transform: scale(0.88, 1.14) translateY(-7px) } 72% { transform: scale(1.06, 0.95) } }
@media (prefers-reduced-motion: reduce) { .bate :is(img, svg) { animation: none } .abrindo :is(img, svg) { animation: none; opacity: 0.6 } }

.balao { position: absolute; overflow: hidden; text-shadow: var(--sombra-texto) }
.balao > div { width: max-content }
.balao .dica { max-width: 320px; padding: 5px 12px; line-height: 18px; white-space: pre-line }
.balao :is(.janelas, .menu) { width: 260px; padding: 8px }
.balao .previa { display: flex; gap: 4px; padding: 6px }
.em-pe-balao .previa { flex-direction: column }
.previa article { padding: 0 8px 8px; border-radius: calc(var(--raio-painel) - 6px) }
.previa article:hover { background: var(--botao) }
.previa article.ativa { box-shadow: inset 0 0 0 1.5px var(--apagado) }
.previa header { display: flex; align-items: center; gap: 8px; height: 32px }
.previa header b { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.previa .x { width: 26px; height: 26px; margin-right: -6px; border-radius: var(--raio-botao); background: none }
.previa .miniatura { width: 100%; padding: 0; border-radius: 0; scale: 1 }
.balao h1 { overflow: hidden; padding: 2px 8px 6px; white-space: nowrap; text-overflow: ellipsis; font: var(--peso-titulo) var(--letra) var(--fonte) }
.balao ul { max-height: 178px; margin: 0; padding: 0; overflow-y: auto; list-style: none; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.balao .menu ul { margin-bottom: 6px; padding-bottom: 6px; border-bottom: 1px solid var(--separador) }
.balao li { display: flex; border-radius: var(--raio-campo) }
.balao li:hover, .balao .menu > button:hover, .balao .do-app button:hover { background: var(--botao) }
.balao li.ativa button:first-child { font-weight: 600 }
.balao li button { background: none }
.balao li button:first-child { display: block; flex: 1; min-width: 0; width: auto; height: 34px; padding: 0 8px; overflow: hidden; line-height: 34px; white-space: nowrap; text-overflow: ellipsis }
.balao .x { flex: none; width: 34px; height: 34px }
.balao .x:hover { background: var(--botao-foco) }
.balao .do-app { margin-bottom: 6px; padding-bottom: 6px; border-bottom: 1px solid var(--separador) }
.balao .do-app h2 { padding: 2px 8px 4px; font: 400 var(--letra-2) var(--fonte); color: var(--texto-2) }
.balao .do-app span:not(.icone-de-app) { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.balao .menu .do-app button { height: 28px }
.balao :is(.menu > button, .do-app button) { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 34px; padding: 0 8px; border-radius: var(--raio-campo); background: none }
.balao svg { flex: none; width: 16px }
</style>
