<script setup lang="ts">
// O PC pelo controle: a tela cheia, e o painel que o botão Xbox abre por cima de qualquer programa.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { config, mudar, type App } from "../config";
import { opcoesEnergia } from "../energia";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { icones, pedirIcone } from "../icones";
import { acervoAbrir, gravacaoLer, type Gravacao, type Medidas, brilhoLer, brilhoMudar, configAbrirEm, dockFixados, dockLer, energiaMudar, iniciarApps, micLer, micMudar, ouvir, palcoEsconder, palcoFecharPrograma, palcoGravar, palcoInteiro, palcoIr, palcoJogar, palcoJogos, palcoMedidas, palcoMostrar, palcoMouse, palcoPronto, pulsoAbrir, somLer, somMudar, topoLer, widgetsTelas, type EstadoDoPalco, type EstadoTopo, type Jogo, type Som } from "../ponte";
import { suave } from "../suave";
import { andar, ir, type Direcao } from "./andar";
import { continuar, doApp, doJogo, linhaDeMedidas, procurar, quando, tempo, type Item } from "./itens";

const raiz = ref<HTMLElement>(), estado = ref<EstadoDoPalco>({ painel: false, ligado: false, bateria: null, mouse: false, exclusivo: false, frente: null });
const jogos = ref<Jogo[]>([]), fixos = ref<App[]>([]), todosApps = ref<App[]>([]), rede = ref<EstadoTopo["rede"]>(), hora = ref(""), telas = ref(1);
const abas = ["Início", "Jogos", "Apps", "PC"], aba = ref(0), foco = ref<Item>(), abrindo = ref(""), fala = ref("");
type Sobre = { tipo: "busca" } | { tipo: "painel" } | { tipo: "saidas" } | { tipo: "opcoes"; item: Item } | { tipo: "confirma"; texto: string; sim: () => unknown };
const pilha = ref<Sobre[]>([]), sobre = computed(() => pilha.value.at(-1));

const aVista = computed(() => jogos.value.filter((j) => !config.value.palco.escondidos.includes(j.id)));
const apps = computed(() => config.value.palco.apps ?? fixos.value);
const inicio = computed(() => continuar(aVista.value, [...apps.value, ...todosApps.value.filter((a) => !apps.value.some((b) => b.id === a.id))], config.value.palco.usos));
const itens = computed(() => (aba.value === 0 ? (inicio.value.length ? inicio.value : apps.value.map(doApp)) : aba.value === 1 ? aVista.value.map(doJogo) : aba.value === 2 ? apps.value.map(doApp) : []));
const fatos = computed(() => { const j = foco.value?.jogo; return j ? [tempo(j.minutos) && [tempo(j.minutos), "jogados"], quando(j.ultima) && [quando(j.ultima), "última vez"], j.mouse && ["Mouse", "este jogo pede"]].filter(Boolean) as [string, string][] : []; });
const corIcone = computed(() => (foco.value && !foco.value.jogo?.fundo ? icones.get(foco.value.icone) : null));
watch(foco, (f) => { if (f?.icone) void pedirIcone(f.icone); });

// ---------- abrir ----------
let espera = 0;
function falar(t: string) { fala.value = t; clearTimeout(espera); espera = window.setTimeout(() => (fala.value = ""), 2600); }
async function abrir(i: Item, mouse = i.jogo?.mouse ?? true) {
  pilha.value = []; abrindo.value = i.nome;
  window.setTimeout(() => (abrindo.value = ""), 12000);
  await palcoJogar(i.id, mouse).catch((e) => { abrindo.value = ""; falar(String(e)); });
}
/** O que não foi feito para controle abre já com ele de mouse. */
const comMouse = (f: () => unknown) => async () => { await palcoMouse(true); await f(); };
const confirmar = (texto: string, sim: () => unknown) => pilha.value.push({ tipo: "confirma", texto, sim });
const silencio = computed(() => config.value.ilha.silencio);
const calar = () => mudar({ ilha: { silencio: !silencio.value } });
const proximaTela = async () => { await mudar({ palco: { tela: (config.value.palco.tela + 1) % telas.value } }); await palcoInteiro(); };
interface Peca { icone: NomeIcone; nome: string; sobre: string; faz: () => unknown }
const pecas = computed<Peca[]>(() => [
  { icone: "rato", nome: "Usar como mouse", sobre: "Direcional anda, A clica, Y abre o teclado", faz: async () => { await palcoMouse(true); await palcoEsconder(); } },
  { icone: "monitor", nome: "Área de trabalho", sobre: "O botão Xbox traz o Palco de volta", faz: palcoEsconder },
  { icone: "pasta", nome: "Acervo", sobre: "As suas pastas", faz: comMouse(() => acervoAbrir("")) },
  { icone: "pulso", nome: "Pulso", sobre: "Uso do PC e temperatura", faz: comMouse(pulsoAbrir) },
  { icone: "volume", nome: "Saída de som", sobre: saidaAtual.value, faz: () => pilha.value.push({ tipo: "saidas" }) },
  ...(telas.value > 1 ? [{ icone: "janelas" as const, nome: "Trocar de tela", sobre: config.value.palco.tela ? `Na tela ${config.value.palco.tela + 1}` : "Na principal", faz: proximaTela }] : []),
  { icone: "silencio", nome: "Não perturbe", sobre: silencio.value ? "Ligado" : "Desligado", faz: calar },
  { icone: "engrenagem", nome: "Configurações", sobre: "As do Palco", faz: comMouse(() => configAbrirEm("palco")) },
  ...energia.value,
]);
const energia = computed<Peca[]>(() => opcoesEnergia.filter((o) => o.acao !== "bloquear").map((o) => ({ icone: o.icone, nome: o.nome, sobre: "", faz: () => confirmar(`${o.nome} o PC?`, () => energiaMudar(o.acao)) })));

// ---------- painel ----------
const som = ref<Som>(), brilho = ref<number>(), mic = ref<{ mudo: boolean } | null>(null), janelas = ref<{ h: number; titulo: string; id: string }[]>([]);
const saidaAtual = computed(() => som.value?.saidas.find((s) => s.atual)?.nome.replace(/\s*\(.*\)$/, "") ?? "");
const mandarVolume = suave((volume: number) => somMudar({ volume, mudo: false })), mandarBrilho = suave((b: number) => brilhoMudar(0, b));
async function lerPainel() {
  void somLer().then((s) => (som.value = s), () => 0);
  void brilhoLer().then((m) => (brilho.value = m[0]?.brilho), () => 0);
  void micLer().then((m) => (mic.value = m), () => 0);
  void dockLer().then(([l]) => (janelas.value = l.flatMap((i) => i.janelas.map((j) => ({ h: j.h, titulo: j.titulo || i.nome, id: i.id }))).filter((j) => j.titulo !== "Palco do Vitral" && j.h !== estado.value.frente?.[0]).slice(0, 6)), () => 0);
}
function barra(qual: "volume" | "brilho", passo: number) {
  const v = (x: number) => Math.round(Math.min(1, Math.max(0, x + passo)) * 100) / 100;
  if (qual === "volume" && som.value) { som.value = { ...som.value, volume: v(som.value.volume), mudo: false }; void mandarVolume(som.value.volume); }
  if (qual === "brilho" && brilho.value !== undefined) { brilho.value = v(brilho.value); void mandarBrilho(brilho.value); }
}
// Uma vez por segundo, e só com o painel na tela.
const medidas = ref<Medidas>(), gravacao = ref<Gravacao | null>(null);
const medir = async () => { const [m, g] = await Promise.all([palcoMedidas().catch(() => undefined), gravacaoLer().catch(() => null)]); medidas.value = m; gravacao.value = g; };
let relogio = 0;
watch(() => pilha.value.some((s) => s.tipo === "painel"), (sim) => { clearInterval(relogio); if (sim) { void medir(); relogio = window.setInterval(() => void medir(), 1000); } });
onBeforeUnmount(() => clearInterval(relogio));
const gravando = computed(() => { const g = gravacao.value; if (!g) return config.value.captura.mic ? "A tela e o microfone" : "A tela do jogo"; const s = Math.floor(g.tempo / 1000); return g.fase === "salvando" ? "Salvando" : g.fase === "gravando" ? `Parar${g.mic ? ", com microfone" : ""}, ${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}` : `Começa em ${g.faltam}`; });
/** Os três segundos de espera são para dar tempo de o painel sair da frente. */
const gravar = async () => { const nova = !gravacao.value; if (!(await palcoGravar().then(() => true, (e) => { falar(String(e)); return false; }))) return; if (nova && estado.value.painel) fecharCamada(); else void medir(); };
const trocarMic = async () => { if (mic.value) { mic.value = { ...mic.value, mudo: !mic.value.mudo }; await micMudar(mic.value.mudo).catch(() => 0); } };
const usarSaida = async (id: string) => { await somMudar({ saida: id }); pilha.value.pop(); await lerPainel(); };

// ---------- busca ----------
const texto = ref(""), teclas = [..."1234567890qwertyuiopasdfghjklçzxcvbnm"];
const achados = computed(() => procurar([...aVista.value.map(doJogo), ...todosApps.value.map(doApp)], texto.value));
function digitar(t: string) { texto.value = t === "<" ? texto.value.slice(0, -1) : (texto.value + t).slice(0, 40); }

// ---------- controle e teclado ----------
const voltar: HTMLElement[] = [];
const focar = (e?: Element | null) => { const d = e ?? raiz.value?.querySelector("[data-camada]:last-of-type [data-comeco]") ?? raiz.value?.querySelector("[data-camada]:last-of-type [data-f]"); ir(d as HTMLElement | undefined); };
watch(() => pilha.value.length, async (n, antes) => {
  if (n > antes) voltar.push(document.activeElement as HTMLElement);
  const de = n < antes ? voltar.splice(n)[0] : undefined;
  if (sobre.value?.tipo === "painel" || sobre.value?.tipo === "saidas") void lerPainel();
  if (sobre.value?.tipo === "busca" && n > antes) { texto.value = ""; if (!todosApps.value.length) void iniciarApps(false).then((l) => (todosApps.value = l), () => 0); }
  await nextTick(); focar(de?.isConnected ? de : null);
}, { flush: "post" });
const trocarAba = async (p: number) => { if (sobre.value) return; aba.value = (aba.value + p + abas.length) % abas.length; await nextTick(); focar(); };
const irPara = async (n: number) => { aba.value = n; await nextTick(); focar(); };
function fecharCamada() {
  // O painel que veio sozinho, por cima de um programa, some e devolve o programa.
  if (pilha.value.length > 1 || (sobre.value && !estado.value.painel)) pilha.value.pop();
  else if (estado.value.painel) { pilha.value = []; void palcoEsconder(); }
}
function opcoes() { const id = (document.activeElement as HTMLElement | null)?.dataset.item, item = id ? itens.value.find((i) => i.id === id) : undefined; if (item && !sobre.value) pilha.value.push({ tipo: "opcoes", item }); }
function apertar(b: string) {
  if (abrindo.value && b === "b") { abrindo.value = ""; return; }
  const e = document.activeElement as HTMLElement | null, camada = raiz.value?.querySelector("[data-camada]:last-of-type");
  switch (b) {
    case "cima": case "baixo": case "esquerda": case "direita": {
      const q = e?.dataset.barra as "volume" | "brilho" | undefined;
      if (q && (b === "esquerda" || b === "direita")) return barra(q, b === "direita" ? 0.05 : -0.05);
      if (camada) andar(camada, b as Direcao);
      return;
    }
    case "a": if (e && camada?.contains(e)) e.click(); else focar(); return;
    case "b": if (sobre.value || estado.value.painel) fecharCamada(); else if (aba.value) void irPara(0); else void palcoEsconder(); return;
    case "x": if (sobre.value?.tipo === "busca") digitar("<"); else opcoes(); return;
    case "menu": opcoes(); return;
    case "y": if (sobre.value?.tipo === "busca") digitar(" "); else if (!sobre.value) pilha.value.push({ tipo: "busca" }); return;
    case "lb": return void trocarAba(-1);
    case "rb": return void trocarAba(1);
    case "guia": if (sobre.value?.tipo === "painel") fecharCamada(); else { pilha.value = []; pilha.value.push({ tipo: "painel" }); }
  }
}
const mapa: Record<string, string> = { ArrowUp: "cima", ArrowDown: "baixo", ArrowLeft: "esquerda", ArrowRight: "direita", Enter: "a", Escape: "b", Tab: "guia", PageUp: "lb", PageDown: "rb", F1: "menu", F3: "y" };
function tecla(e: KeyboardEvent) {
  if (sobre.value?.tipo === "busca" && !e.ctrlKey && !e.altKey && (e.key.length === 1 || e.key === "Backspace")) { e.preventDefault(); return digitar(e.key === "Backspace" ? "<" : e.key); }
  const b = mapa[e.key];
  if (b && !e.altKey) { e.preventDefault(); apertar(b); }
}
function focou(e: FocusEvent) {
  const d = e.target as HTMLElement;
  raiz.value?.querySelectorAll("[data-aqui]").forEach((x) => x !== d && x.removeAttribute("data-aqui")); d.dataset.aqui = "";
  const i = d.dataset.item && itens.value.find((x) => x.id === d.dataset.item);
  if (i) foco.value = i;
  d.scrollIntoView({ block: "nearest", inline: "center", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
}

// ---------- vida ----------
function chegou(e: EstadoDoPalco) {
  const antes = estado.value; estado.value = e;
  if (e.painel && !antes.painel) { pilha.value = []; void nextTick(() => pilha.value.push({ tipo: "painel" })); }
  else if (!e.painel && antes.painel) pilha.value = [];
}
const ler = async () => { jogos.value = await palcoJogos().catch(() => jogos.value); };
const tique = () => { hora.value = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }); };
const voltouAqui = () => { tique(); void ler(); void topoLer(false).then((t) => (rede.value = t.rede), () => 0); void nextTick(() => { if (!raiz.value?.contains(document.activeElement) || document.activeElement === document.body) focar(); }); };
const saiu = () => { abrindo.value = ""; };
let bate = 0;
onMounted(async () => {
  document.documentElement.classList.add("do-palco");
  ouvir("palco", chegou); ouvir("palco-botao", apertar);
  addEventListener("keydown", tecla); addEventListener("focus", voltouAqui); addEventListener("blur", saiu);
  tique(); bate = window.setInterval(() => { if (document.hasFocus()) tique(); }, 5000);
  const [e, f] = await Promise.all([palcoPronto().catch(() => estado.value), dockFixados().catch(() => []), ler(), somLer().then((s) => (som.value = s), () => 0), widgetsTelas().then((t) => (telas.value = t.length), () => 0)]);
  fixos.value = f;
  if (Object.keys(config.value.palco.usos).some((k) => !jogos.value.some((j) => j.id === k))) void iniciarApps(false).then((l) => (todosApps.value = l), () => 0);
  chegou(e); await nextTick(); foco.value = itens.value[0]; focar();
  await palcoMostrar(); voltouAqui();
});
onBeforeUnmount(() => { removeEventListener("keydown", tecla); removeEventListener("focus", voltouAqui); removeEventListener("blur", saiu); clearInterval(bate); clearTimeout(espera); });
const esconderJogo = (i: Item) => { pilha.value.pop(); void mudar({ palco: { escondidos: [...config.value.palco.escondidos, i.id] } }); };
const tirarApp = (i: Item) => { pilha.value.pop(); void mudar({ palco: { apps: apps.value.filter((a) => a.id !== i.id) } }); };
const porApp = (i: Item) => { pilha.value.pop(); void mudar({ palco: { apps: [...apps.value, { id: i.id, nome: i.nome }] } }); };
const bateria = computed(() => (estado.value.bateria == null ? "" : ["acabando", "baixa", "média", "cheia"][estado.value.bateria]));
</script>

<template>
  <div ref="raiz" class="palco" :class="{ 'so-painel': estado.painel }" @focusin="focou" @contextmenu.prevent>
    <template v-if="!estado.painel">
      <div class="p-fundo" aria-hidden="true">
        <Transition name="p-troca"><img v-if="foco?.jogo?.fundo" :key="foco.jogo.fundo" :src="foco.jogo.fundo" alt="" /><img v-else-if="corIcone" :key="corIcone" class="p-cor" :src="corIcone" alt="" /></Transition>
      </div>
      <div class="p-tela" data-camada :inert="!!sobre">
        <header>
          <span class="p-tecla">LB</span>
          <nav><button v-for="(a, i) in abas" :key="a" tabindex="-1" :class="{ atual: i === aba }" :aria-current="i === aba ? 'page' : undefined" @click="irPara(i)">{{ a }}</button></nav>
          <span class="p-tecla">RB</span>
          <div class="p-estado"><span :class="{ apagado: !estado.ligado }"><Icone nome="controle" :tamanho="26" />{{ estado.ligado ? bateria && `Bateria ${bateria}` : "Sem controle" }}</span><Icone v-if="rede" :nome="rede.tipo === 'wifi' ? 'wifi' : rede.tipo === 'cabo' ? 'cabo' : 'semRede'" :tamanho="24" /><b>{{ hora }}</b></div>
        </header>

        <main :class="{ 'p-aba': aba }">
          <section v-if="aba === 0 && foco" class="p-heroi">
            <img v-if="foco.jogo?.logo" :key="foco.id" :src="foco.jogo.logo" :alt="foco.nome" /><h1 v-else>{{ foco.nome }}</h1>
            <p v-if="fatos.length"><span v-for="[a, b] in fatos" :key="b"><b>{{ a }}</b> {{ b }}</span></p>
          </section>
          <template v-if="aba === 0">
            <h2>{{ inicio.length ? "Continuar" : "Apps" }}</h2>
            <div class="p-linha"><button v-for="i in itens" :key="i.id" class="p-carta" data-f :data-item="i.id" @click="abrir(i)"><img v-if="i.jogo?.deitada" :src="i.jogo.deitada" :alt="i.nome" /><template v-else><IconeApp :id="i.icone" :tamanho="72" /><span>{{ i.nome }}<small>{{ i.sobre }}</small></span></template></button></div>
          </template>
          <template v-else-if="aba === 1">
            <h1>Jogos</h1>
            <p v-if="foco && itens.length" class="p-nota"><b>{{ foco.nome }}</b> {{ [foco.sobre, ...fatos.map((f) => f.join(" "))].join(", ") }}</p>
            <p v-if="!itens.length" class="p-nota">Nenhum jogo instalado da Steam, Riot, Epic, GOG ou Xbox. Os outros você põe em Apps.</p>
            <div class="p-grade de-pe"><button v-for="i in itens" :key="i.id" class="p-carta" data-f :data-item="i.id" @click="abrir(i)"><img v-if="i.jogo?.capa" :src="i.jogo.capa" :alt="i.nome" /><template v-else><IconeApp :id="i.icone" :tamanho="96" /><span>{{ i.nome }}</span></template></button></div>
          </template>
          <template v-else-if="aba === 2">
            <h1>Apps</h1>
            <div class="p-grade apps"><button v-for="i in itens" :key="i.id" class="p-carta app" data-f :data-item="i.id" @click="abrir(i)"><IconeApp :id="i.icone" :tamanho="64" /><span>{{ i.nome }}</span></button></div>
          </template>
          <template v-else>
            <h1>PC</h1>
            <div class="p-grade pecas"><button v-for="p in pecas" :key="p.nome" class="p-peca" data-f @click="p.faz()"><Icone :nome="p.icone" :tamanho="34" /><span>{{ p.nome }}<small v-if="p.sobre">{{ p.sobre }}</small></span></button></div>
          </template>
        </main>

        <footer><span><i class="p-tecla a">A</i>Abrir</span><span><i class="p-tecla b">B</i>{{ aba ? "Voltar" : "Área de trabalho" }}</span><span v-if="aba !== 3"><i class="p-tecla x">X</i>Opções</span><span><i class="p-tecla y">Y</i>Buscar</span><span><i class="p-tecla">Xbox</i>Painel</span></footer>
      </div>
    </template>

    <div v-for="(s, n) in pilha" :key="n" class="p-sombra" :class="s.tipo" data-camada :inert="n < pilha.length - 1" @click.self="fecharCamada">
      <div v-if="s.tipo === 'painel'" class="p-caixa p-lado">
        <div v-if="medidas && linhaDeMedidas(medidas).length" class="p-medidas"><span v-for="[nome, valor] in linhaDeMedidas(medidas)" :key="nome"><b>{{ valor }}</b>{{ nome }}</span></div>
        <template v-if="estado.frente && estado.painel">
          <button class="p-op" data-f data-comeco @click="fecharCamada"><Icone nome="tocar" :tamanho="26" /><span>Voltar<small>{{ estado.frente[1] }}</small></span></button>
          <div class="p-duas"><button class="p-op" data-f @click="palcoInteiro"><Icone nome="casa" :tamanho="26" /><span>Palco</span></button><button class="p-op" data-f @click="confirmar(`Fechar ${estado.frente[1]}?`, palcoFecharPrograma)"><Icone nome="fechar" :tamanho="22" /><span>Fechar</span></button></div>
        </template>
        <div class="p-duas">
          <button class="p-op" :class="{ sim: config.palco.fps }" data-f :aria-pressed="config.palco.fps" @click="mudar({ palco: { fps: !config.palco.fps } })"><Icone nome="grafico" :tamanho="26" /><span>Mostrar FPS<small>{{ medidas?.falta ? (medidas.falta === "velho" ? "Atualize o Pulso" : "Ligue no Pulso") : config.palco.fps && estado.exclusivo ? "Só em janela sem bordas" : config.palco.fps ? "No canto do jogo" : "Desligado" }}</small></span></button>
          <button class="p-op" :class="{ sim: gravacao }" data-f :aria-pressed="!!gravacao" @click="gravar"><Icone :nome="gravacao ? 'parar' : 'gravar'" :tamanho="26" /><span>Gravar<small>{{ gravando }}</small></span></button>
        </div>
        <p v-if="estado.exclusivo && estado.painel" class="p-nota">Este jogo sai da tela cheia para o painel aparecer, e volta quando ele fecha. Em janela sem bordas, nas opções do jogo, ele nem sai.</p>
        <button v-if="som" class="p-barra" data-f data-barra="volume"><span>Volume<output>{{ Math.round(som.volume * 100) }}</output></span><u><i :style="{ width: `${som.volume * 100}%` }" /></u></button>
        <button v-if="brilho !== undefined" class="p-barra" data-f data-barra="brilho"><span>Brilho<output>{{ Math.round(brilho * 100) }}</output></span><u><i :style="{ width: `${brilho * 100}%` }" /></u></button>
        <div class="p-duas">
          <button class="p-op" data-f @click="pilha.push({ tipo: 'saidas' })"><Icone nome="volume" :tamanho="26" /><span>Som<small>{{ saidaAtual }}</small></span></button>
          <button v-if="mic" class="p-op" :class="{ sim: mic.mudo }" data-f :aria-pressed="mic.mudo" @click="trocarMic"><Icone :nome="mic.mudo ? 'micMudo' : 'mic'" :tamanho="26" /><span>Microfone<small>{{ mic.mudo ? "Mudo" : "Ligado" }}</small></span></button>
          <button class="p-op" :class="{ sim: silencio }" data-f :aria-pressed="silencio" @click="calar"><Icone nome="silencio" :tamanho="26" /><span>Não perturbe</span></button>
          <button class="p-op" :class="{ sim: estado.mouse }" data-f :aria-pressed="estado.mouse" @click="palcoMouse(!estado.mouse)"><Icone nome="rato" :tamanho="26" /><span>Modo mouse<small>{{ estado.mouse ? "Ligado" : "Desligado" }}</small></span></button>
        </div>
        <template v-if="janelas.length"><h2>Abertos</h2><button v-for="j in janelas" :key="j.h" class="p-op" data-f @click="palcoIr(j.h)"><IconeApp :id="j.id" :tamanho="30" /><span>{{ j.titulo }}</span></button></template>
        <h2>PC</h2>
        <div class="p-duas"><button v-for="e in energia" :key="e.nome" class="p-op" data-f @click="e.faz()"><Icone :nome="e.icone" :tamanho="24" /><span>{{ e.nome }}</span></button></div>
      </div>
      <div v-else-if="s.tipo === 'busca'" class="p-caixa p-meio largo">
        <div class="p-texto" :class="{ vazio: !texto }">{{ texto || "Jogo ou app" }}</div>
        <div class="p-achados"><button v-for="i in achados" :key="i.id" class="p-op" data-f @click="abrir(i)"><IconeApp v-if="i.icone" :id="i.icone" :tamanho="30" /><Icone v-else nome="controle" :tamanho="28" /><span>{{ i.nome }}<small>{{ i.sobre }}</small></span></button><p v-if="texto && !achados.length">Nada com esse nome.</p></div>
        <div class="p-letras"><button v-for="t in teclas" :key="t" data-f :data-comeco="t === 'g' ? '' : undefined" @click="digitar(t)">{{ t }}</button><button data-f aria-label="Apagar" @click="digitar('<')"><Icone nome="esquerda" :tamanho="20" /></button><button class="longo" data-f @click="digitar(' ')">espaço</button></div>
        <footer><span><i class="p-tecla x">X</i>Apagar</span><span><i class="p-tecla y">Y</i>Espaço</span><span><i class="p-tecla b">B</i>Fechar</span></footer>
      </div>
      <div v-else-if="s.tipo === 'saidas'" class="p-caixa p-meio"><h2>Saída de som</h2><button v-for="o in som?.saidas" :key="o.id" class="p-op" :class="{ sim: o.atual }" data-f :data-comeco="o.atual ? '' : undefined" @click="usarSaida(o.id)"><Icone nome="volume" :tamanho="26" /><span>{{ o.nome }}</span></button></div>
      <div v-else-if="s.tipo === 'opcoes'" class="p-caixa p-meio">
        <h2>{{ s.item.nome }}</h2>
        <button class="p-op" data-f @click="abrir(s.item, false)"><Icone nome="controle" :tamanho="28" /><span>Abrir com o controle</span></button>
        <button class="p-op" data-f @click="abrir(s.item, true)"><Icone nome="rato" :tamanho="26" /><span>Abrir com o modo mouse</span></button>
        <button v-if="s.item.jogo?.pasta" class="p-op" data-f @click="comMouse(() => acervoAbrir(s.item.jogo!.pasta))()"><Icone nome="pasta" :tamanho="26" /><span>Abrir a pasta</span></button>
        <button v-if="s.item.jogo" class="p-op" data-f @click="esconderJogo(s.item)"><Icone nome="fechar" :tamanho="22" /><span>Esconder do Palco<small>Volta pelas configurações</small></span></button>
        <button v-else-if="apps.some((a) => a.id === s.item.id)" class="p-op" data-f @click="tirarApp(s.item)"><Icone nome="fechar" :tamanho="22" /><span>Tirar da aba Apps</span></button>
        <button v-else class="p-op" data-f @click="porApp(s.item)"><Icone nome="mais" :tamanho="22" /><span>Pôr na aba Apps</span></button>
      </div>
      <div v-else class="p-caixa p-meio"><h2>{{ s.texto }}</h2><div class="p-duas"><button class="p-op" data-f @click="s.sim()"><span>Sim</span></button><button class="p-op" data-f data-comeco @click="pilha.pop()"><span>Não</span></button></div></div>
    </div>

    <div v-if="abrindo && !estado.painel" class="p-abrindo"><i /><b>Abrindo {{ abrindo }}</b></div>
    <div v-if="fala" class="p-fala" role="status">{{ fala }}</div>
  </div>
</template>

<style src="./palco.css"></style>
