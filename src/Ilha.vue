<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Capa from "./Capa.vue";
import { animarVidro, estiloDe } from "./cartoes";
import Icone from "./Icone.vue";
import ImagemApp from "./ImagemApp.vue";
import { icones, pedirIcone } from "./icones";
import { usarMusica } from "./musica";
import { config } from "./config";
import { avisoAbrir, avisoFechar, micLer, micMudar, ondaLigar, ouvir, painelAlternar, type Aviso, type Microfone, type Musica } from "./ponte";
import { tema } from "./temas";
import Tocador from "./Tocador.vue";

const JANELA = 560, TOPO = 8, LADO = 36;
const { musica, capa, posicao, progresso, temMusica, mover } = usarMusica(trocou);
const aberta = ref(false);
/** O mouse está no topo da tela ou em cima da ilha. Quem olha é o Rust, porque escondida ela não recebe o mouse. */
const perto = ref(false);
/** Trocou a música: aparece um pouco para mostrar o nome. */
const aviso = ref(false);
/** Notificações novas do Windows, na ordem de chegada. A primeira é a que está na ilha. */
const fila = ref<Aviso[]>([]);
/** Fica com o último texto enquanto a ilha encolhe, para não esvaziar no meio da animação. */
const recado = ref<Aviso>();
const hora = ref("");
const larguraMini = ref(140);
const mini = ref<HTMLElement>();
let micBate = 0, relogio = 0, saindo = 0, avisando = 0, passando = 0, faixa = "";

const barraFixa = computed(() => config.value.topo.ligada && config.value.topo.fixa);
const visivel = computed(() => !config.value.ilha.retratil || barraFixa.value || perto.value || aviso.value || aberta.value || fila.value.length > 0);
/** O recado passa na frente do player, e o player volta depois. */
const modo = computed(() => (fila.value.length ? "recado" : aberta.value ? "aberta" : "mini"));
const cartao = computed(() => {
  const { raioAberta, raioFechada } = tema.value;
  const [w, h, r] = { mini: [larguraMini.value, 36, raioFechada], aberta: [440, 138, raioAberta], recado: [400, fila.value[0]?.acoes.length ? 112 : 72, raioAberta] }[modo.value];
  return { x: Math.round((JANELA - w) / 2), y: visivel.value ? TOPO : -h - TOPO, w, h, r };
});
/** O microfone acompanha a barra de cima: não vem junto quando a ilha aparece só para avisar algo. */
const mic = ref<Microfone | null>(null);
const micVisivel = computed(() => config.value.topo.ligada && !!mic.value && modo.value === "mini" && (barraFixa.value || perto.value));
const cartaoMic = computed(() => ({ x: Math.round((JANELA + larguraMini.value) / 2) + 8, y: micVisivel.value ? TOPO : -LADO - TOPO, w: LADO, h: LADO, r: tema.value.raioFechada }));
async function lerMic() { mic.value = await micLer().catch(() => null); }
watch(() => config.value.topo.ligada && (barraFixa.value || perto.value), (olhar) => {
  clearInterval(micBate);
  if (olhar) { void lerMic(); micBate = window.setInterval(lerMic, 2000); }
}, { immediate: true, flush: "post" });
async function trocarMic() { if (!mic.value) return; mic.value.mudo = !mic.value.mudo; await micMudar(mic.value.mudo).catch(() => {}); void lerMic(); }

const data = ref("");
const passarHora = () => {
  const d = new Date();
  hora.value = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  data.value = d.toLocaleDateString("pt-BR", { weekday: "long", day: "numeric", month: "long" });
};
/** Música nova ou mudança na atual. */
function trocou(m: Musica) {
  if (!m.titulo) aberta.value = false;
  const nova = m.titulo && `${m.titulo}|${m.artista}`;
  if (nova && nova !== faixa) {
    faixa = nova;
    if (m.tocando && config.value.ilha.avisarTroca) {
      aviso.value = true;
      clearTimeout(avisando);
      avisando = window.setTimeout(() => (aviso.value = false), 4000);
    }
  }
}
const abrir = () => { if (temMusica.value) aberta.value = true; else void painelAlternar("agenda"); };
function aproximar(chegou: boolean) {
  clearTimeout(saindo);
  if (chegou) { perto.value = true; clearTimeout(passando); return; }
  if (fila.value.length && !fila.value[0].espera) contar(1500);
  saindo = window.setTimeout(() => { perto.value = false; aberta.value = false; }, 700);
}

function contar(ms: number) { clearTimeout(passando); passando = window.setTimeout(() => fila.value.shift(), ms); }
/** O ícone do menu Iniciar é maior e mais nítido que o que vem no aviso, que fica de reserva. */
function chegouRecado(a: Aviso) { void pedirIcone(a.appId); fila.value.push(a); }
function abrirRecado(qual?: number) { const a = fila.value.shift(); if (a) void avisoAbrir(a.id, qual).catch(() => 0); }
/** O aviso sumiu do Windows. O comum já some sozinho; o que esperava a pessoa não tem mais o que esperar. */
function saiuRecado(ids: number[]) { fila.value = fila.value.filter((a) => !a.espera || !ids.includes(a.id)); }
function dispensarRecado() { const a = fila.value.shift(); if (a) void avisoFechar(a.id); }
// Com gente na fila cada um fica menos tempo. Com o mouse em cima, espera a pessoa ler.
watch(() => [fila.value[0]?.id, fila.value.length > 1], () => {
  if (!fila.value.length) return clearTimeout(passando);
  recado.value = fila.value[0];
  const a = fila.value[0];
  // Um minuto é mais do que qualquer ligação toca. Passou disso, o app esqueceu o aviso ali.
  if (a.espera) return contar(60000);
  if (!perto.value) contar(fila.value.length > 1 ? 3000 : a.importante || a.acoes.length ? 10000 : 6000);
}, { flush: "sync" });

const cartoes = computed(() => [cartao.value, cartaoMic.value]);
animarVidro(cartoes);
watch(() => aberta.value && !!musica.value?.tocando, (l) => void ondaLigar(l));

const medida = new ResizeObserver(() => { if (mini.value) larguraMini.value = Math.min(400, Math.max(96, mini.value.offsetWidth)); });
onMounted(() => {
  if (mini.value) medida.observe(mini.value);
  ouvir("perto", aproximar);
  ouvir("recado", chegouRecado);
  ouvir("recado-saiu", saiuRecado);
  relogio = window.setInterval(passarHora, 1000);
  passarHora();
});
onBeforeUnmount(() => { medida.disconnect(); clearInterval(relogio); clearInterval(micBate); clearTimeout(saindo); clearTimeout(avisando); clearTimeout(passando); });
</script>

<template>
  <main class="ilha placa anda" :class="`modo-${modo}`" :style="estiloDe(cartao)" :inert="!visivel" @contextmenu.prevent>
    <div ref="mini" class="mini" role="button" :aria-label="temMusica ? 'Abrir player' : 'Abrir agenda'" :inert="modo !== 'mini'" @click="abrir">
      <button class="grade-mini" title="Dashboard" aria-label="Dashboard" @click.stop="painelAlternar('dash')"><Icone nome="painel" :tamanho="14" /></button>
      <template v-if="temMusica">
        <Capa v-if="capa" :src="capa" :pontos="11" />
        <Icone v-else nome="nota" />
        <span class="nome">{{ musica!.titulo }}</span>
        <span v-if="musica!.artista" class="de">{{ musica!.artista }}</span>
        <button v-if="!config.topo.ligada" class="relogio-mini" title="Agenda" @click.stop="painelAlternar('agenda')">{{ hora }}</button>
        <span class="linha"><b :style="{ transform: `scaleX(${progresso})` }" /></span>
      </template>
      <span v-else class="nome">{{ config.topo.ligada ? data : hora }}</span>
    </div>

    <section v-if="temMusica" class="player" :inert="modo !== 'aberta'">
      <Tocador :musica="musica!" :capa="capa" :posicao="posicao" :progresso="progresso" :ativa="aberta" @mover="mover" />
    </section>

    <section class="recado-caixa" :class="{ 'com-botoes': recado?.acoes.length }" :inert="modo !== 'recado'" aria-live="polite">
      <template v-if="recado">
        <button class="ler" :title="`Abrir ${recado.app}`" @click="abrirRecado()">
          <ImagemApp v-if="icones.get(recado.appId) ?? recado.icone" :src="icones.get(recado.appId) ?? recado.icone" :tamanho="32" /><Icone v-else nome="aviso" :tamanho="26" />
          <span><small>{{ recado.app }}<template v-if="fila.length > 1">, mais {{ fila.length - 1 }}</template></small><b>{{ recado.titulo || recado.app }}</b><i>{{ recado.texto }}</i></span>
        </button>
        <button class="tirar" aria-label="Dispensar" @click="dispensarRecado"><Icone nome="fechar" :tamanho="12" /></button>
        <div v-if="recado.acoes.length" class="botoes-recado"><button v-for="(a, n) in recado.acoes" :key="n" :title="a" @click="abrirRecado(n)">{{ a }}</button></div>
      </template>
    </section>
  </main>
  <div class="microfone placa anda" :class="{ mudo: mic?.mudo }" :style="estiloDe(cartaoMic)" :inert="!micVisivel" @contextmenu.prevent>
    <button :aria-pressed="!!mic?.mudo" :aria-label="mic?.mudo ? 'Ligar o microfone' : 'Calar o microfone'" :title="mic ? `${mic.mudo ? 'Microfone mudo' : mic.emUso ? 'Microfone em uso' : 'Microfone ligado'}: ${mic.nome}` : ''" @click="trocarMic"><Icone :nome="mic?.mudo ? 'micMudo' : 'mic'" /></button>
    <i v-if="mic?.emUso && !mic.mudo" />
  </div>
</template>

<style>
.microfone { display: grid; place-items: center }
.microfone button { background: none }
.microfone button:hover { background: var(--botao-foco) }
.microfone.mudo { color: var(--alerta) }
/* Algum programa está escutando. */
.microfone i { position: absolute; top: 7px; right: 7px; width: 6px; height: 6px; border-radius: var(--raio-botao); background: var(--alerta) }

.mini { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; align-items: center; gap: 8px; width: max-content; max-width: 400px; height: 36px; padding: 0 16px 0 8px; font-size: 13px; white-space: nowrap; cursor: pointer; transition: opacity 0.18s 0.16s }
.grade-mini { flex: none; width: 24px; height: 24px; background: none }
.mini .arte { width: 22px; height: 22px; border-radius: 6px }
.mini .nome { overflow: hidden; text-overflow: ellipsis; font-weight: 600; font-variant-numeric: tabular-nums }
.mini .de { flex: none; max-width: 35%; overflow: hidden; text-overflow: ellipsis; color: var(--texto-2) }
.mini .linha { position: absolute; left: 18px; right: 18px; bottom: 4px; height: 2px; border-radius: 1px; overflow: hidden; background: #ffffff24 }
.mini .linha b { display: block; height: 100%; background: var(--texto); transform-origin: left }
.relogio-mini { flex: none; width: auto; margin-right: -8px; padding: 0 8px; height: 24px; font-variant-numeric: tabular-nums; border-radius: var(--raio-chave) }
:is(.modo-aberta, .modo-recado) .mini { opacity: 0; transition-delay: 0s }

.player { position: absolute; top: 0; left: 50%; translate: -50% 0; width: 440px; opacity: 0; transition: opacity 0.14s }
.modo-aberta .player { opacity: 1; transition: opacity 0.28s 0.12s }
.recado-caixa { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; align-items: center; width: 400px; height: 72px; padding: 0 10px 0 0; opacity: 0; transition: opacity 0.14s }
.modo-recado .recado-caixa { opacity: 1; transition: opacity 0.28s 0.12s }
.recado-caixa .ler { display: flex; flex: 1; align-items: center; gap: 12px; min-width: 0; width: auto; height: 100%; padding: 0 8px 0 16px; background: none; border-radius: 0; box-shadow: none }
.recado-caixa .ler:active { scale: 1 }
.recado-caixa .ler > :is(img, svg) { flex: none }
.recado-caixa span { flex: 1; min-width: 0; line-height: 1.3 }
.recado-caixa :is(small, b, i) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-style: normal }
.recado-caixa small { font-size: var(--letra-2); color: var(--texto-2) }
.recado-caixa b { font-size: var(--letra); font-weight: 600 }
.recado-caixa i { font-size: var(--letra); color: var(--texto-2) }
.recado-caixa .tirar { flex: none }
.recado-caixa.com-botoes { flex-wrap: wrap; height: 112px }
.recado-caixa.com-botoes .ler { height: 68px }
.botoes-recado { display: flex; gap: 6px; width: 100%; padding: 0 6px 0 16px }
.botoes-recado button { flex: 1; min-width: 0; height: 32px; border-radius: var(--raio-campo); background: var(--botao); padding: 0 10px; overflow: hidden; font-size: var(--letra); white-space: nowrap; text-overflow: ellipsis }
.botoes-recado button:hover { background: var(--botao-foco) }
</style>
