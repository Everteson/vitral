<script setup lang="ts">
// Menu Iniciar. A janela fica pronta e escondida; quem manda aparecer e sumir é o Rust (`iniciar.rs`).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { usarPainel } from "../cartoes";
import { config, mudar, type App } from "../config";
import { opcoesEnergia, type Acao } from "../energia";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { brilhoLer, brilhoMudar, configAbrir, configAbrirEm, acervoAbrir, energiaMudar, luzMudar, micMudar, painelAlternar, planoMudar, pulsoAbrir, somMudar, fecharJanela, iniciarAgir, iniciarApps, iniciarArquivos, iniciarLer, iniciarPronto, mostrarJanela, ouvir, perfilLer, dockFixados, type Perfil, type Recente } from "../ponte";
import { secoes } from "../configuracoes/nomes";
import { lerCotacao } from "../moedas";
import { conhecerTemas, temas } from "../temas";
import { porLetra, procurar } from "./busca";
import { fazer, lerMoeda, type Cotacao, type Pronto } from "./fazer";
import { paginas } from "./paginas";

const raiz = ref<HTMLElement>(), campo = ref<HTMLInputElement>(), rolo = ref<HTMLElement>(), grade = ref<HTMLElement>();
usarPainel(raiz, true);

const texto = ref(""), fixados = ref<App[]>([]), recentes = ref<Recente[]>([]), apps = ref<App[]>([]), perfil = ref<Perfil>(), energia = ref(false), erro = ref("");
const letras = computed(() => porLetra(apps.value));

// ---------- abrir e fechar ----------
let lidos = 0;
async function ler() { const [f, r] = await iniciarLer(); if (JSON.stringify(f) !== JSON.stringify(fixados.value) && !ordemAgora.value) fixados.value = f; if (JSON.stringify(r) !== JSON.stringify(recentes.value)) recentes.value = r; }
/** Ler todos leva meio segundo: mostra os que já conhece e confere os novos por trás. */
async function lerApps() { if (!apps.value.length) apps.value = await iniciarApps(false); if (Date.now() - lidos > 120000) { lidos = Date.now(); const n = await iniciarApps(true); if (n.length !== apps.value.length || n.some((a, i) => a.id !== apps.value[i].id)) apps.value = n; } }
function zerar() { texto.value = ""; erro.value = ""; energia.value = false; menu.value = null; if (rolo.value) rolo.value.scrollTop = 0; }
const focar = () => campo.value?.focus();
onMounted(async () => {
  addEventListener("focus", focar);
  ouvir("iniciar", async (abrir) => {
    zerar();
    if (!abrir) return;
    void ler().catch(() => {}); void lerApps().catch((e) => (erro.value = `Não li os apps: ${e}`));
    await nextTick(); await mostrarJanela(); focar();
  });
  await Promise.allSettled([ler(), lerApps(), conhecerTemas(), perfilLer().then((p) => (perfil.value = p))]);
  void iniciarPronto();
});
onBeforeUnmount(() => { removeEventListener("focus", focar); clearTimeout(espera); });
const agir = (acao: Parameters<typeof iniciarAgir>[0], alvo: string) => iniciarAgir(acao, alvo).catch((e) => { erro.value = String(e); });
function desligar(a: Acao) { void energiaMudar(a); void fecharJanela(); }

// ---------- busca ----------
interface Achado { chave: string; nome: string; sobre?: string; app?: string; icone?: NomeIcone; abrir: () => void; menu?: App }
const arquivos = ref<Recente[]>([]);
let espera = 0, pedido = 0;
const cotacao = ref<Cotacao | null>(null), certeza = ref("");
watch(texto, (t) => { certeza.value = ""; if (config.value.iniciar.fazer && config.value.iniciar.moedas && lerMoeda(t)) void lerCotacao().then((c) => (cotacao.value = c)); });
const feitos = computed(() => (config.value.iniciar.fazer && texto.value.trim() ? fazer(texto.value, { cotacao: config.value.iniciar.moedas ? cotacao.value : null, temas: Object.entries(temas.value).map(([id, x]) => ({ id, nome: x.nome })), secoes }) : { certas: [], outras: [] }));
async function cumprir(p: Pronto) {
  // O que fecha os programas pede uma segunda vez.
  if (p.confirma && certeza.value !== p.chave) { certeza.value = p.chave; return; }
  try {
    const o = p.ordem;
    if (p.copia) await navigator.clipboard.writeText(p.copia);
    if (o) switch (o.faz) {
      case "energia": await energiaMudar(o.valor); break;
      case "plano": await planoMudar(o.qual, o.valor); if (o.qual === "desligar" && o.valor === "nao") await planoMudar("suspender", "nao"); break;
      case "volume": await somMudar({ volume: o.valor, mudo: false }); break;
      case "brilho": await Promise.all((await brilhoLer()).map((m) => brilhoMudar(m.id, o.valor))); break;
      case "mudo": await somMudar({ mudo: o.valor }); break;
      case "luz": await luzMudar(o.valor); break;
      case "microfone": await micMudar(!o.valor); break;
      case "silencio": await mudar({ ilha: { silencio: o.valor } }); break;
      case "tema": await mudar({ tema: o.valor }); break;
      case "config": await configAbrirEm(o.valor); break;
      case "painel": await painelAlternar(o.valor); break;
      case "pulso": await pulsoAbrir(); break;
      case "acervo": await acervoAbrir(); break;
    }
    void fecharJanela();
  } catch (e) { erro.value = `Não deu: ${e}`; }
}
const emAchado = (p: Pronto): Achado => ({ chave: p.chave, nome: certeza.value === p.chave ? `${p.nome}? Enter de novo` : p.nome, sobre: p.sobre, icone: p.icone, abrir: () => void cumprir(p) });
watch(texto, (t) => {
  clearTimeout(espera); menu.value = null; if (rolo.value) rolo.value.scrollTop = 0;
  const este = ++pedido;
  if (!config.value.iniciar.arquivos || t.trim().length < 2) { arquivos.value = []; return; }
  espera = window.setTimeout(async () => { const l = await iniciarArquivos(t).catch(() => []); if (este === pedido) arquivos.value = l; }, config.value.indice.ligado ? 50 : 160);
});
const grupos = computed<{ nome: string; itens: Achado[] }[]>(() => {
  const t = texto.value.trim();
  if (!t) return [];
  const v = [
    { nome: "Resposta", itens: feitos.value.certas.map(emAchado) },
    { nome: "Apps", itens: procurar(apps.value, t, (a) => [a.nome], 5).map((a): Achado => ({ chave: a.id, nome: a.nome, app: a.id, menu: a, abrir: () => agir("abrir", a.id) })) },
    { nome: "No Vitral", itens: feitos.value.outras.map(emAchado) },
    { nome: "Configurações", itens: procurar(paginas, t, (p) => [p.nome, p.extra], 3).map((p): Achado => ({ chave: p.alvo, nome: p.nome, icone: "engrenagem", abrir: () => agir("pagina", p.alvo) })) },
    { nome: "Arquivos", itens: arquivos.value.map((a): Achado => ({ chave: a.id, nome: a.nome, sobre: a.sobre, app: a.id, menu: { id: a.id, nome: a.nome }, abrir: () => agir("abrir", a.id) })) },
    { nome: "Continuar em", itens: [{ chave: "web", nome: `Pesquisar “${t}” na internet`, icone: "busca", abrir: () => agir("web", t) }, { chave: "explorador", nome: config.value.indice.ligado ? `Ver tudo com “${t}” no Acervo` : `Procurar “${t}” no Explorador`, icone: "painel", abrir: () => agir("arquivos", t) }] as Achado[] },
  ];
  return v.filter((g) => g.itens.length);
});
const primeiro = computed(() => grupos.value[0]?.itens[0]);

// ---------- teclado ----------
/** As setas vão para o item mais perto naquela direção, na grade ou na lista. */
function navegar(e: KeyboardEvent) {
  const noCampo = document.activeElement === campo.value;
  if (e.key === "Escape" && menu.value) { menu.value = null; e.stopPropagation(); return; }
  if (e.key === "Enter" && noCampo) { e.preventDefault(); primeiro.value?.abrir(); return; }
  if (!noCampo && !e.ctrlKey && !e.altKey && (e.key.length === 1 && e.key !== " " || e.key === "Backspace")) { focar(); return; }
  const d = { ArrowDown: [0, 1], ArrowUp: [0, -1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[e.key];
  if (!d || (noCampo && d[0])) return;
  e.preventDefault();
  const todos = [...(raiz.value?.querySelectorAll<HTMLElement>("[data-ir]") ?? [])];
  // No campo, o primeiro resultado já está marcado: descer leva ao segundo.
  if (noCampo) { if (d[1] > 0) (texto.value.trim() ? todos[1] ?? todos[0] : todos[0])?.focus(); return; }
  const a = document.activeElement!.getBoundingClientRect(), meio = (r: DOMRect) => [r.x + r.width / 2, r.y + r.height / 2];
  const [x, y] = meio(a); let melhor: HTMLElement | undefined, menor = Infinity;
  for (const b of todos) {
    const [bx, by] = meio(b.getBoundingClientRect()), frente = (bx - x) * d[0] + (by - y) * d[1], lado = Math.abs((bx - x) * d[1]) + Math.abs((by - y) * d[0]);
    if (frente > 4 && (!d[0] || lado < 8) && frente * 4 + lado < menor) { menor = frente * 4 + lado; melhor = b; }
  }
  if (melhor) melhor.focus(); else if (d[1] < 0) focar();
}

// ---------- menu do botão direito ----------
const menu = ref<{ app: App; x: number; y: number; arquivo: boolean } | null>(null), noDock = ref<App[]>([]);
async function abrirMenu(e: MouseEvent, app: App) {
  const r = raiz.value!.getBoundingClientRect();
  noDock.value = config.value.dock.apps ?? (await dockFixados().catch(() => []));
  menu.value = { app, x: Math.min(e.clientX - r.x, r.width - 236), y: Math.min(e.clientY - r.y, r.height - 176), arquivo: app.id.startsWith("exe:") && !/\.exe$/i.test(app.id) };
}
const tem = (l: App[], a: App) => l.some((b) => b.id === a.id), so = (l: App[]) => l.map(({ id, nome }) => ({ id, nome }));
const daLoja = (a: App) => a.id.includes("!");
async function trocarFixado(a: App) { const l = tem(fixados.value, a) ? fixados.value.filter((b) => b.id !== a.id) : [...fixados.value, a]; menu.value = null; fixados.value = l; await mudar({ iniciar: { apps: so(l) } }); }
async function trocarDock(a: App) { const l = tem(noDock.value, a) ? noDock.value.filter((b) => b.id !== a.id) : [...noDock.value, a]; menu.value = null; await mudar({ dock: { apps: so(l) } }); }

// ---------- ordenar os fixados ----------
const COLUNAS = 7, ALTO = 84;
const ordemAgora = ref<App[] | null>(null), levando = ref(""), aVista = computed(() => ordemAgora.value ?? fixados.value);
let arraste: { app: App; x: number; y: number; andou: boolean } | null = null, arrastou = false;
function pegar(e: PointerEvent, app: App) { if (e.button) return; arrastou = false; arraste = { app, x: e.clientX, y: e.clientY, andou: false }; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); }
function levar(e: PointerEvent) {
  const a = arraste, g = grade.value;
  if (!a || !g || (!a.andou && Math.hypot(e.clientX - a.x, e.clientY - a.y) < 8)) return;
  a.andou = true; levando.value = a.app.id; menu.value = null;
  const r = g.getBoundingClientRect(), l = [...aVista.value], entre = (v: number, m: number) => Math.min(m, Math.max(0, Math.floor(v)));
  const para = Math.min(l.length - 1, entre((e.clientY - r.y) / ALTO, 99) * COLUNAS + entre((e.clientX - r.x) / (r.width / COLUNAS), COLUNAS - 1)), de = l.findIndex((b) => b.id === a.app.id);
  if (de >= 0 && de !== para) { l.splice(para, 0, ...l.splice(de, 1)); ordemAgora.value = l; }
}
async function soltar() {
  const a = arraste; arraste = null; levando.value = "";
  if (!a?.andou) return;
  arrastou = true; window.setTimeout(() => (arrastou = false), 100);
  if (ordemAgora.value) { fixados.value = ordemAgora.value; await mudar({ iniciar: { apps: so(fixados.value) } }); ordemAgora.value = null; }
}
function abrirFixado(a: App) { if (arrastou) { arrastou = false; return; } void agir("abrir", a.id); }
</script>

<template>
  <div ref="raiz" class="coluna">
    <article class="iniciar placa" data-cartao @keydown="navegar" @click="menu = null" @contextmenu.prevent>
      <label class="campo-busca"><Icone nome="busca" :tamanho="18" /><input ref="campo" v-model="texto" type="text" spellcheck="false" maxlength="120" placeholder="Pesquisar apps, configurações e arquivos" aria-label="Pesquisar" /><button v-if="texto" aria-label="Limpar" @click.prevent="texto = ''; focar()"><Icone nome="fechar" :tamanho="12" /></button></label>

      <div ref="rolo" class="rolo">
        <template v-if="!texto.trim()">
          <h2>Fixados</h2>
          <div ref="grade" class="fixados">
            <TransitionGroup name="troca">
              <button v-for="a in aVista" :key="a.id" data-ir :class="{ levando: levando === a.id }" :title="a.nome" @click="abrirFixado(a)" @contextmenu.prevent="abrirMenu($event, a)" @pointerdown="pegar($event, a)" @pointermove="levar" @pointerup="soltar" @pointercancel="soltar"><IconeApp :id="a.id" /><span>{{ a.nome }}</span></button>
            </TransitionGroup>
          </div>
          <p v-if="!aVista.length" class="fraco">Clique com o botão direito num app da lista para fixar aqui.</p>

          <template v-if="recentes.length">
            <h2>Recentes</h2>
            <div class="recentes">
              <button v-for="r in recentes" :key="r.id" class="linha-app" data-ir :title="r.nome" @click="agir('abrir', r.id)" @contextmenu.prevent="abrirMenu($event, r)"><IconeApp :id="r.id" :tamanho="28" /><span>{{ r.nome }}<small>{{ r.sobre }}</small></span></button>
            </div>
          </template>

          <h2>Todos os apps</h2>
          <section v-for="g in letras" :key="g.letra" class="letra">
            <h3>{{ g.letra }}</h3>
            <button v-for="a in g.itens" :key="a.id" class="linha-app" data-ir :title="a.nome" @click="agir('abrir', a.id)" @contextmenu.prevent="abrirMenu($event, a)"><IconeApp :id="a.id" :tamanho="24" /><span>{{ a.nome }}</span></button>
          </section>
        </template>

        <template v-else>
          <section v-for="g in grupos" :key="g.nome" class="achados">
            <h2>{{ g.nome }}</h2>
            <button v-for="a in g.itens" :key="a.chave" class="linha-app" :class="{ primeiro: a.chave === primeiro?.chave }" data-ir :title="a.sobre ? `${a.sobre}\\${a.nome}` : a.nome" @click="a.abrir()" @contextmenu.prevent="a.menu && abrirMenu($event, a.menu)"><IconeApp v-if="a.app" :id="a.app" :tamanho="28" /><i v-else class="simbolo"><Icone :nome="a.icone!" :tamanho="18" /></i><span>{{ a.nome }}<small v-if="a.sobre">{{ a.sobre }}</small></span></button>
          </section>
        </template>
      </div>

      <footer>
        <template v-if="!energia">
          <img v-if="perfil?.foto" :src="perfil.foto" alt="" width="32" height="32" /><span v-else class="inicial">{{ (config.dash.nome || perfil?.nome || "?").charAt(0).toUpperCase() }}</span>
          <strong>{{ erro || config.dash.nome || perfil?.nome }}</strong>
          <button aria-label="Configurações do Windows" title="Configurações do Windows" @click="agir('pagina', 'ms-settings:')"><Icone nome="janelas" /></button>
          <button aria-label="Configurações do Vitral" title="Configurações do Vitral" @click="configAbrir(); fecharJanela()"><Icone nome="engrenagem" /></button>
          <button aria-label="Energia" title="Bloquear, suspender, reiniciar ou desligar" @click="energia = true"><Icone nome="sair" /></button>
        </template>
        <template v-else>
          <button class="com-nome" @click="desligar('bloquear')"><Icone nome="cadeado" :tamanho="14" />Bloquear</button>
          <button v-for="o in opcoesEnergia" :key="o.acao" class="com-nome" @click="desligar(o.acao)"><Icone :nome="o.icone" :tamanho="14" />{{ o.nome }}</button>
          <button aria-label="Voltar" title="Voltar" @click="energia = false"><Icone nome="fechar" :tamanho="12" /></button>
        </template>
      </footer>

      <div v-if="menu" class="menu-iniciar" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @click.stop>
        <template v-if="!menu.arquivo">
          <button @click="trocarFixado(menu.app)"><Icone nome="fixar" />{{ tem(fixados, menu.app) ? "Tirar do Iniciar" : "Fixar no Iniciar" }}</button>
          <button @click="trocarDock(menu.app)"><Icone nome="dock" />{{ tem(noDock, menu.app) ? "Tirar do dock" : "Fixar no dock" }}</button>
          <button v-if="!daLoja(menu.app)" @click="agir('admin', menu.app.id)"><Icone nome="cadeado" />Abrir como administrador</button>
        </template>
        <button v-if="!daLoja(menu.app)" @click="agir('local', menu.app.id)"><Icone nome="painel" />Abrir o local do arquivo</button>
        <button v-if="daLoja(menu.app)" @click="agir('pagina', 'ms-settings:appsfeatures')"><Icone nome="engrenagem" />Aplicativos instalados</button>
      </div>
    </article>
  </div>
</template>

<style>
.coluna .placa.iniciar { display: flex; flex-direction: column; height: 100% }
.iniciar .campo-busca { display: flex; flex: none; align-items: center; gap: 12px; height: 44px; margin: 14px 14px 0; padding: 0 8px 0 14px; background: var(--campo); border-radius: var(--raio-campo) }
.campo-busca:focus-within { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.campo-busca input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; font: inherit; font-size: calc(var(--letra) + 1px); color: var(--texto); background: none; user-select: text }
.coluna .campo-busca input:focus-visible { outline: 0 }
.campo-busca input::placeholder { color: var(--texto-2) }
.campo-busca button { background: none }
.rolo { flex: 1; min-height: 0; padding: 4px 14px 14px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.iniciar h2 { padding: 12px 6px 6px; font: var(--peso-titulo) var(--letra-titulo)/22px var(--fonte-titulo) }
.iniciar .fraco { padding: 6px }
.fixados { display: grid; grid-template-columns: repeat(7, 1fr); grid-auto-rows: 84px }
.fixados button { display: flex; flex-direction: column; align-items: center; justify-content: flex-start; gap: 6px; width: auto; height: 80px; margin: 2px 1px; padding: 10px 1px 0; border-radius: var(--raio-campo); background: none; touch-action: none }
.fixados button > span:last-child { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; width: 100%; font-size: var(--letra-2); line-height: 14px; text-align: center; overflow-wrap: break-word }
.fixados .levando { opacity: 0.6 }
.recentes, .letra { display: grid; grid-template-columns: 1fr 1fr; gap: 2px }
.letra { content-visibility: auto; contain-intrinsic-size: auto 120px }
.letra h3 { grid-column: 1 / -1; padding: 8px 10px 2px; font-size: var(--letra); font-weight: 600; color: var(--texto-2) }
.linha-app { display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; min-width: 0; height: 44px; padding: 0 10px; border-radius: var(--raio-campo); background: none }
.letra .linha-app { height: 40px }
.linha-app > span:last-child { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; line-height: 17px }
.linha-app small { display: block; overflow: hidden; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
.linha-app .simbolo { display: grid; flex: none; place-items: center; width: 28px; height: 28px; border-radius: var(--raio-chave); background: var(--botao) }
.iniciar :is(.linha-app, .fixados button):is(:hover, :focus), .iniciar:has(.campo-busca input:focus) .primeiro { background: var(--botao) }
.iniciar footer { display: flex; flex: none; align-items: center; gap: 8px; height: 56px; padding: 0 14px 0 20px; border-top: 1px solid var(--separador) }
.iniciar footer :is(img, .inicial) { flex: none; width: 32px; height: 32px; border-radius: 50%; object-fit: cover }
.iniciar .inicial { display: grid; place-items: center; font-weight: 600; background: var(--botao) }
.iniciar footer strong { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 600 }
.iniciar footer button { flex: none; width: 34px; height: 34px }
.iniciar footer .com-nome { display: flex; flex: 1; gap: 8px; justify-content: center; width: auto; border-radius: var(--raio-campo) }
.menu-iniciar { position: absolute; z-index: 3; width: 228px; padding: 6px; border-radius: var(--raio-campo); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 8px 24px #00000059 }
.menu-iniciar button { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 34px; padding: 0 10px; border-radius: calc(var(--raio-campo) - 4px); background: none }
.menu-iniciar button:hover { background: var(--botao-foco) }
</style>
