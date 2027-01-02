<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { inteiro } from "./acervo/pasta";
import { anotarRitmo, nomes, parte, resto } from "./acervo/ritmo";
import Capa from "./Capa.vue";
import { animarVidro, estiloDe } from "./cartoes";
import Icone, { type NomeIcone } from "./Icone.vue";
import CaraDoAviso from "./CaraDoAviso.vue";
import { pedirIcone } from "./icones";
import { usarMusica } from "./musica";
import { mandarCara } from "./cara";
import { config } from "./config";
import Responder from "./Responder.vue";
import { acervoObra, avisoAbrir, avisoFechar, ilhaEscrever, micLer, micMudar, ondaLigar, ouvir, painelAlternar, type Aviso, type Medidor, type Microfone, type Musica, type Obra } from "./ponte";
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
/** Um atalho mexeu no som: mostra o quanto, por um instante. */
const medidor = ref<Medidor>(), medindo = ref(false);
function mediu(m: Medidor, ms = 1600) { medidor.value = m; medindo.value = true; clearTimeout(medidaBate); medidaBate = window.setTimeout(() => (medindo.value = false), ms); }
/** As cópias do Acervo, quando ele não está na frente. Aparece no começo, se recolhe e volta com o mouse. */
const copias = ref<Obra[]>(), copia = ref<Obra>(), comecou = ref(false);
let comecando = 0;
function andou(lista: Obra[]) {
  anotarRitmo(lista);
  if (lista.length && !copias.value?.length) { comecou.value = true; clearTimeout(comecando); comecando = window.setTimeout(() => (comecou.value = false), 5000); }
  if (!lista.length) comecou.value = false;
  copias.value = lista;
  // Guarda a última enquanto a ilha encolhe.
  if (lista[0]) copia.value = lista[0];
}
const copiando = computed(() => !!copias.value?.length);
const prontas: Record<string, string> = { copiar: "Cópia pronta", mover: "Tudo movido", lixeira: "Na Lixeira", apagar: "Apagado", extrair: "Extraído", compactar: "Compactado", esvaziar: "Lixeira vazia" };
function terminou(f: { acao: string; feitos: number; falhas: number }) { mediu(f.falhas ? { icone: "aviso", nome: `${inteiro(f.falhas)} não ${f.falhas > 1 ? "deram" : "deu"} certo`, valor: null, texto: "veja no Acervo" } : { icone: "pasta", nome: prontas[f.acao] ?? "Pronto", valor: null, texto: f.feitos > 1 ? `${inteiro(f.feitos)} itens` : "" }, 4000); }
const hora = ref(""), escrevendo = ref(false);
const larguraMini = ref(140);
const mini = ref<HTMLElement>();
let micBate = 0, relogio = 0, saindo = 0, avisando = 0, passando = 0, medidaBate = 0, faixa = "";

const barraFixa = computed(() => config.value.topo.ligada && config.value.topo.fixa);
const visivel = computed(() => !config.value.ilha.retratil || barraFixa.value || perto.value || aviso.value || aberta.value || medindo.value || comecou.value || fila.value.length > 0);
/** O recado passa na frente do player, e o player volta depois. */
const modo = computed(() => (fila.value.length ? "recado" : medindo.value ? "medidor" : aberta.value ? (copiando.value ? "copia" : temMusica.value ? "aberta" : "mini") : "mini"));
/** A resposta não foi, e o motivo ocupa mais uma linha. */
const falhou = ref(false);
const temCampo = computed(() => fila.value[0]?.campo != null);
const cartao = computed(() => {
  const { raioAberta, raioFechada } = tema.value;
  const [w, h, r] = { mini: [larguraMini.value, 36, raioFechada], medidor: [300, 44, raioFechada], aberta: [440, 138, raioAberta], copia: [400, 40 + 62 * Math.max(1, Math.min(2, copias.value?.length ?? 1)) - 22, raioAberta], recado: [400, 72 + (fila.value[0]?.acoes.length ? 40 : 0) + (temCampo.value ? 40 + (falhou.value ? 22 : 0) : 0), raioAberta] }[modo.value];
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
  if (!m.titulo && !copiando.value) aberta.value = false;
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
const abrir = () => { if (copiando.value || temMusica.value) aberta.value = true; else void painelAlternar("agenda"); };
function aproximar(chegou: boolean) {
  clearTimeout(saindo);
  if (chegou) { perto.value = true; clearTimeout(passando); return; }
  if (fila.value.length && !fila.value[0].espera) contar(resposta.value?.escrito() ? 30000 : 1500);
  saindo = window.setTimeout(() => { perto.value = false; aberta.value = false; }, 700);
}

/** Enquanto a pessoa escreve, nada passa na frente nem some. */
const resposta = ref<InstanceType<typeof Responder>>();
let largou = 0;
function escrever(tem: boolean) {
  clearTimeout(largou);
  if (tem && escrevendo.value) return;
  // Ao trazer o teclado para a ilha, o campo perde o foco por um instante e recupera.
  if (!tem) { largou = window.setTimeout(() => { if (!document.hasFocus() || !document.activeElement?.matches(".responder input")) parou(); }, 200); return; }
  pegou(true);
}
const parou = () => pegou(false);
function pegou(tem: boolean) {
  escrevendo.value = tem;
  void ilhaEscrever(tem);
  if (tem) clearTimeout(passando); else if (fila.value.length) contar(resposta.value?.escrito() ? 30000 : 4000);
}
function respondeu() { fila.value.shift(); }
function contar(ms: number) { if (escrevendo.value) return; clearTimeout(passando); passando = window.setTimeout(() => fila.value.shift(), ms); }
/** O ícone do menu Iniciar é maior e mais nítido que o que vem no aviso, que fica de reserva. */
function chegouRecado(a: Aviso) { if (a.appId) void pedirIcone(a.appId); fila.value.push(a); }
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
  if (!perto.value) contar(fila.value.length > 1 ? 3000 : a.importante || a.acoes.length || a.campo != null ? 10000 : 6000);
}, { flush: "sync" });

mandarCara();
const cartoes = computed(() => [cartao.value, cartaoMic.value]);
animarVidro(cartoes);
watch(() => aberta.value && !!musica.value?.tocando, (l) => void ondaLigar(l));

const medida = new ResizeObserver(() => { if (mini.value) larguraMini.value = Math.min(400, Math.max(96, mini.value.offsetWidth)); });
onMounted(() => {
  if (mini.value) medida.observe(mini.value);
  ouvir("perto", aproximar);
  void ilhaEscrever(false);
  ouvir("medidor", (m) => mediu(m));
  ouvir("obras-ilha", andou);
  ouvir("obra-ilha-fim", terminou);
  ouvir("recado", chegouRecado);
  ouvir("recado-saiu", saiuRecado);
  relogio = window.setInterval(passarHora, 1000);
  passarHora();
});
onBeforeUnmount(() => { medida.disconnect(); clearInterval(relogio); clearInterval(micBate); clearTimeout(saindo); clearTimeout(avisando); clearTimeout(passando); clearTimeout(medidaBate); clearTimeout(comecando); });
</script>

<template>
  <main class="ilha placa anda" :class="`modo-${modo}`" :style="estiloDe(cartao)" :inert="!visivel" @contextmenu.prevent>
    <div ref="mini" class="mini" role="button" :aria-label="copiando ? 'Ver a cópia' : temMusica ? 'Abrir player' : 'Abrir agenda'" :inert="modo !== 'mini'" @click="abrir">
      <button class="grade-mini" title="Dashboard" aria-label="Dashboard" @click.stop="painelAlternar('dash')"><Icone nome="painel" :tamanho="14" /></button>
      <template v-if="copiando">
        <Icone nome="copiar" />
        <span class="nome">{{ nomes[copia!.acao] }}</span>
        <span class="de">{{ copia!.parada ? "em pausa" : `${Math.floor(parte(copia!) * 100)}%` }}</span>
        <span class="linha"><b :style="{ transform: `scaleX(${parte(copia!)})` }" /></span>
      </template>
      <template v-else-if="temMusica">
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

    <section class="copias-ilha" :inert="modo !== 'copia'">
      <div v-for="o in copias?.length ? copias.slice(0, 2) : copia ? [copia] : []" :key="o.id">
        <b>{{ nomes[o.acao] }}</b><small>{{ o.nome }}</small>
        <button :aria-label="o.parada ? 'Continuar' : 'Pausar'" :title="o.parada ? 'Continuar' : 'Pausar'" @click="acervoObra(o.id, o.parada ? 'seguir' : 'parar')"><Icone :nome="o.parada ? 'tocar' : 'pausar'" :tamanho="13" /></button><button aria-label="Cancelar" title="Cancelar" @click="acervoObra(o.id, 'cancelar')"><Icone nome="fechar" :tamanho="12" /></button>
        <span><i :style="{ transform: `scaleX(${parte(o)})` }" /></span><small class="resto">{{ Math.floor(parte(o) * 100) }}%, {{ resto(o) }}</small>
      </div>
    </section>

    <section class="medidor" :inert="modo !== 'medidor'" aria-live="polite"><template v-if="medidor"><Icone :nome="medidor.icone as NomeIcone" :tamanho="18" /><b>{{ medidor.nome }}</b><template v-if="medidor.valor !== null"><span><i :style="{ transform: `scaleX(${medidor.valor})` }" /></span><small>{{ Math.round(medidor.valor * 100) }}</small></template><small v-else>{{ medidor.texto }}</small></template></section>

    <section class="recado-caixa" :class="{ 'com-botoes': recado?.acoes.length || recado?.campo != null }" :style="{ height: `${72 + (recado?.acoes.length ? 40 : 0) + (recado?.campo != null ? 40 + (falhou ? 22 : 0) : 0)}px` }" :inert="modo !== 'recado'" aria-live="polite">
      <template v-if="recado">
        <button class="ler" :title="`Abrir ${recado.app}`" @click="abrirRecado()">
          <img v-if="recado.foto" class="foto-recado" :src="recado.foto" alt="" /><CaraDoAviso v-else :aviso="recado" :tamanho="recado.rosto && config.avisos.imagens ? 44 : 32" />
          <span class="texto-recado"><small>{{ recado.app }}<template v-if="fila.length > 1">, mais {{ fila.length - 1 }}</template></small><b>{{ recado.titulo || recado.app }}</b><i>{{ recado.texto }}</i></span>
          <img v-if="recado.figura && config.avisos.imagens" class="foto-recado" :src="recado.figura" alt="" />
        </button>
        <button class="tirar" aria-label="Dispensar" @click="dispensarRecado"><Icone nome="fechar" :tamanho="12" /></button>
        <div v-if="recado.acoes.length" class="botoes-recado"><button v-for="(a, n) in recado.acoes" :key="n" :title="a" @click="abrirRecado(n)">{{ a }}</button></div>
        <div v-if="recado.campo != null" class="botoes-recado"><Responder ref="resposta" :key="recado.id" :aviso="recado" @foco="escrever" @enviada="respondeu" @falhou="falhou = $event" /></div>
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
:is(.modo-aberta, .modo-recado, .modo-medidor, .modo-copia) .mini { opacity: 0; transition-delay: 0s }

.player { position: absolute; top: 0; left: 50%; translate: -50% 0; width: 440px; opacity: 0; transition: opacity 0.14s }
.modo-aberta .player { opacity: 1; transition: opacity 0.28s 0.12s }
.copias-ilha { position: absolute; top: 0; left: 50%; translate: -50% 0; display: grid; gap: 10px; width: 400px; padding: 12px 12px 12px 18px; opacity: 0; transition: opacity 0.14s }
.modo-copia .copias-ilha { opacity: 1; transition: opacity 0.28s 0.12s }
.copias-ilha > div { display: grid; grid-template-columns: auto minmax(0, 1fr) 26px 26px; align-items: center; gap: 0 8px; height: 52px }
.copias-ilha b { font-size: var(--letra); font-weight: 600 }
.copias-ilha small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.copias-ilha button { width: 26px; height: 26px; background: none }
.copias-ilha button:hover { background: var(--botao-foco) }
.copias-ilha :is(span, .resto) { grid-column: 1 / -1; margin-right: 6px }
.copias-ilha span { height: 5px; border-radius: 3px; overflow: hidden; background: var(--apagado) }
.copias-ilha i { display: block; height: 100%; background: var(--ligado); transform-origin: left; transition: transform 0.15s linear }
.medidor { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; align-items: center; gap: 10px; width: 300px; height: 44px; padding: 0 18px; opacity: 0; transition: opacity 0.14s }
.modo-medidor .medidor { opacity: 1; transition: opacity 0.2s 0.08s }
.medidor svg { flex: none }
.medidor b { flex: 1 1 0; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra); font-weight: 600 }
.medidor span { flex: 1 1 0; height: 5px; border-radius: 3px; overflow: hidden; background: var(--apagado) }
.medidor i { display: block; height: 100%; background: var(--ligado); transform-origin: left; transition: transform 0.12s }
.medidor small { flex: none; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.recado-caixa { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; align-items: center; width: 400px; height: 72px; padding: 0 10px 0 0; opacity: 0; transition: opacity 0.14s }
.modo-recado .recado-caixa { opacity: 1; transition: opacity 0.28s 0.12s }
.recado-caixa .ler { display: flex; flex: 1; align-items: center; gap: 12px; min-width: 0; width: auto; height: 100%; padding: 0 8px 0 16px; background: none; border-radius: 0; box-shadow: none }
.recado-caixa .ler:active { scale: 1 }
.recado-caixa .ler > :is(img, svg) { flex: none }
.recado-caixa .foto-recado { max-width: 84px; max-height: 50px; border-radius: 6px; box-shadow: 0 1px 6px #00000066 }
.recado-caixa .texto-recado { flex: 1; min-width: 0; line-height: 1.3 }
.recado-caixa :is(small, b, i) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-style: normal }
.recado-caixa small { font-size: var(--letra-2); color: var(--texto-2) }
.recado-caixa b { font-size: var(--letra); font-weight: 600 }
.recado-caixa i { font-size: var(--letra); color: var(--texto-2) }
.recado-caixa .tirar { flex: none }
.recado-caixa.com-botoes { flex-wrap: wrap; align-content: flex-start }
.recado-caixa.com-botoes .ler { height: 68px }
.botoes-recado { display: flex; gap: 6px; width: 100%; padding: 0 6px 0 16px }
.botoes-recado > button { flex: 1; min-width: 0; height: 32px; border-radius: var(--raio-campo); background: var(--botao); padding: 0 10px; overflow: hidden; font-size: var(--letra); white-space: nowrap; text-overflow: ellipsis }
.botoes-recado > button:hover { background: var(--botao-foco) }
.amostra-rolo { position: absolute; visibility: hidden; color: var(--ligado); background: color-mix(in srgb, #8f84d8 85%, transparent) }
[data-tema="camaleao"] .amostra-rolo { background: color-mix(in srgb, var(--cam-destaque, #8f84d8) 80%, var(--cam-baixa, #120e1c)) }
[data-base="pixel"] .amostra-rolo { background: var(--apagado) }
</style>
