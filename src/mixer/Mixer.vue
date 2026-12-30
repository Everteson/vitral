<script setup lang="ts">
// O Mixi com as peças do Vitral: volume geral, de cada app e do microfone, para onde vai o som, e os modos.
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import { config } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { mixerLer, mixerMudar, type EstadoDoMixer, type LinhaDoSom, type OrdemDoMixer, type SaidaDoSom } from "../ponte";
import Deslizante from "../rapido/Deslizante.vue";
import { suave } from "../suave";
import { prontos } from "./modos";

const raiz = ref<HTMLElement>(), embaixo = location.hash.endsWith("-baixo");
usarPainel(raiz);
const estado = ref<EstadoDoMixer>(), erro = ref(""), aberto = ref(""), usado = ref(""), nomeando = ref(false), nome = ref("");
const atual = computed(() => estado.value?.saidas.find((s) => s.atual)), comApps = computed(() => estado.value?.saidas.filter((s) => s.apps.length) ?? []);
const modos = computed(() => [...prontos, ...config.value.som.modos.map((m) => ({ id: m.id, nome: m.nome }))].filter((m) => !config.value.som.escondidos.includes(m.id)));

// Enquanto a pessoa mexe num controle, vale o que ela pôs, e não o que o Windows ainda responde.
const mexidos = new Map<string, { ate: number; volume?: number; mudo?: boolean }>();
function segurar<T extends { volume: number; mudo: boolean }>(chave: string, v: T): T { const m = mexidos.get(chave); if (!m) return v; if (performance.now() > m.ate) { mexidos.delete(chave); return v; } return { ...v, volume: m.volume ?? v.volume, mudo: m.mudo ?? v.mudo }; }
const doApp = (s: SaidaDoSom, a: LinhaDoSom) => `${s.id}|${a.chave}`;
let lendo = false;
async function ler() {
  if (lendo) return;
  lendo = true;
  try {
    const e = await mixerLer();
    estado.value = { saidas: e.saidas.map((s) => ({ ...segurar(s.id, s), apps: s.apps.map((a) => segurar(doApp(s, a), a)) })), mic: e.mic && segurar("mic", e.mic) };
    erro.value = "";
  } catch (e) { erro.value = `Não li o som: ${e}`; }
  lendo = false;
}
void esperar(ler());
const bate = window.setInterval(ler, 150);
onBeforeUnmount(() => clearInterval(bate));

const envios = new Map<string, (o: OrdemDoMixer) => Promise<unknown>>();
const mandar = (o: OrdemDoMixer) => mixerMudar(o).catch((e) => { erro.value = String(e); });
/** Muda na tela na hora, e manda sempre o valor mais novo. */
function mudar(chave: string, alvo: { volume: number; mudo: boolean }, novo: { volume?: number; mudo?: boolean }, ordem: OrdemDoMixer) {
  Object.assign(alvo, novo);
  mexidos.set(chave, { ...mexidos.get(chave), ...novo, ate: performance.now() + 900 });
  // O volume e o mudo vão em filas separadas, para um não engolir o outro.
  const fila = `${chave}:${novo.volume === undefined}`;
  if (!envios.has(fila)) envios.set(fila, suave(mandar));
  void envios.get(fila)!(ordem);
}
const saida = (s: SaidaDoSom, novo: { volume?: number; mudo?: boolean }) => mudar(s.id, s, novo, { tipo: "saida", id: s.id, ...novo });
const app = (s: SaidaDoSom, a: LinhaDoSom, novo: { volume?: number; mudo?: boolean }) => mudar(doApp(s, a), a, novo, { tipo: "app", chave: a.chave, saida: s.id, ...novo });
const mic = (novo: { volume?: number; mudo?: boolean }) => { const m = estado.value?.mic; if (m) mudar("mic", m, novo, { tipo: "microfone", ...novo }); };
/** A roda anda de 2 em 2, e mexer no volume tira do mudo. */
const rodar = (e: WheelEvent, v: number) => ({ volume: Math.min(1, Math.max(0, v - Math.sign(e.deltaY) * 0.02)), mudo: false });
const abrir = (qual: string) => (aberto.value = aberto.value === qual ? "" : qual);
async function escolher(o: OrdemDoMixer) { aberto.value = ""; await mandar(o); void ler(); }
async function modo(id: string) { usado.value = id; mexidos.clear(); await mandar({ tipo: "modo", id }); void ler(); }
async function guardar() { const n = nome.value.trim(); if (!n) return; await mandar({ tipo: "guardar", nome: n }); nomeando.value = false; nome.value = ""; }
/** "Alto-falantes (Realtek Audio)" vira o nome e, menor, o aparelho. */
const partes = (n: string) => /^(.*?)\s*\((.*)\)$/.exec(n)?.slice(1) ?? [n, ""];
const pct = (v: number) => Math.round(v * 100);
</script>

<template>
  <div ref="raiz" class="coluna mixer" :class="{ embaixo }" @contextmenu.prevent>
    <article class="som placa" data-cartao>
      <div v-if="atual" class="faixa" @wheel.prevent="saida(atual, rodar($event, atual.volume))">
        <button :aria-label="atual.mudo ? 'Ativar som' : 'Silenciar'" :aria-pressed="atual.mudo" @click="saida(atual, { mudo: !atual.mudo })"><Icone :nome="atual.mudo ? 'mudo' : 'volume'" :tamanho="18" /></button>
        <Deslizante nome="Volume geral" :valor="atual.volume" :apagado="atual.mudo" @mudar="(v) => saida(atual!, { volume: v, mudo: false })" /><span class="numero">{{ pct(atual.volume) }}</span>
      </div>
      <button v-if="atual" class="saida" :aria-expanded="aberto === 'saida'" @click="abrir('saida')"><Icone :nome="atual.tipo as NomeIcone" /><span>{{ partes(atual.nome)[0] }}<small>{{ partes(atual.nome)[1] }}</small></span><Icone :nome="aberto === 'saida' ? 'cima' : 'baixo'" :tamanho="14" /></button>
      <ul v-if="aberto === 'saida'">
        <li v-for="s in estado?.saidas.filter((s) => !s.atual)" :key="s.id"><button class="saida" @click="escolher({ tipo: 'usar', id: s.id })"><Icone :nome="s.tipo as NomeIcone" /><span>{{ partes(s.nome)[0] }}<small>{{ partes(s.nome)[1] }}</small></span></button></li>
        <li v-if="(estado?.saidas.length ?? 0) < 2" class="fraco">Só existe esta saída.</li>
      </ul>
      <p v-if="erro" class="fraco">{{ erro }}</p>
    </article>

    <article class="som apps-som placa" data-cartao>
      <p v-if="!comApps.length" class="fraco">Nenhum app está usando o som.</p>
      <template v-for="s in comApps" :key="s.id">
        <div v-if="!s.atual" class="faixa outra-saida" @wheel.prevent="saida(s, rodar($event, s.volume))"><button :title="s.nome" :aria-label="`${s.mudo ? 'Ativar' : 'Silenciar'} ${s.nome}`" :aria-pressed="s.mudo" @click="saida(s, { mudo: !s.mudo })"><Icone :nome="s.mudo ? 'mudo' : (s.tipo as NomeIcone)" :tamanho="16" /></button><small>{{ partes(s.nome)[0] }}</small><Deslizante :nome="s.nome" :valor="s.volume" :apagado="s.mudo" @mudar="(v) => saida(s, { volume: v, mudo: false })" /><span class="numero">{{ pct(s.volume) }}</span></div>
        <div v-for="a in s.apps" :key="a.chave" class="app-som" :class="{ mudo: a.mudo }">
          <button class="icone-som" :title="a.mudo ? 'Ativar som' : 'Silenciar'" :aria-label="`${a.mudo ? 'Ativar' : 'Silenciar'} ${a.nome}`" :aria-pressed="a.mudo" @click="app(s, a, { mudo: !a.mudo })"><Icone v-if="a.mudo" nome="mudo" :tamanho="20" /><IconeApp v-else-if="a.app" :id="a.app" :tamanho="26" /><Icone v-else nome="aviso" :tamanho="20" /></button>
          <div @wheel.prevent="app(s, a, rodar($event, a.volume))">
            <header><b>{{ a.nome }}</b><i v-if="a.nivel > 0.01 && !a.mudo" class="tocando" aria-label="Tocando" :style="{ '--n': Math.min(1, a.nivel * 1.6) }"><s /><s /><s /></i><button v-if="a.app" class="mandar" :class="{ mandado: a.mandado }" :aria-expanded="aberto === doApp(s, a)" :aria-label="`Onde ${a.nome} toca`" title="Onde este app toca" @click="abrir(doApp(s, a))"><Icone :nome="s.tipo as NomeIcone" :tamanho="14" /></button></header>
            <div class="faixa"><Deslizante :nome="a.nome" :valor="a.volume" :apagado="a.mudo" @mudar="(v) => app(s, a, { volume: v, mudo: false })" /><span class="numero">{{ pct(a.volume) }}</span></div>
          </div>
          <ul v-if="aberto === doApp(s, a)">
            <li><button class="saida" :class="{ escolhida: !a.mandado }" @click="escolher({ tipo: 'mandar', chave: a.chave, saida: null })"><Icone nome="volume" /><span>A mesma do Windows</span></button></li>
            <li v-for="o in estado?.saidas" :key="o.id"><button class="saida" :class="{ escolhida: a.mandado === o.id }" @click="escolher({ tipo: 'mandar', chave: a.chave, saida: o.id })"><Icone :nome="o.tipo as NomeIcone" /><span>{{ partes(o.nome)[0] }}<small>{{ partes(o.nome)[1] }}</small></span></button></li>
          </ul>
        </div>
      </template>
    </article>

    <article v-if="estado?.mic" class="som placa" data-cartao>
      <div class="faixa" :title="estado.mic.nome" @wheel.prevent="mic(rodar($event, estado.mic.volume))">
        <button :aria-label="estado.mic.mudo ? 'Ligar o microfone' : 'Calar o microfone'" :aria-pressed="estado.mic.mudo" @click="mic({ mudo: !estado.mic.mudo })"><Icone :nome="estado.mic.mudo ? 'micMudo' : 'mic'" :tamanho="18" /></button>
        <div class="com-nivel"><Deslizante nome="Volume do microfone" :valor="estado.mic.volume" :apagado="estado.mic.mudo" @mudar="(v) => mic({ volume: v, mudo: false })" /><i :style="{ transform: `scaleX(${estado.mic.mudo ? 0 : Math.min(1, estado.mic.nivel * 1.4)})` }" /></div><span class="numero">{{ pct(estado.mic.volume) }}</span>
      </div>
    </article>

    <article class="modos-som placa" data-cartao>
      <template v-if="!nomeando"><button v-for="m in modos" :key="m.id" :class="{ usado: usado === m.id }" :title="m.nome" @click="modo(m.id)">{{ m.nome }}</button><button class="so-icone" aria-label="Guardar os volumes de agora" title="Guardar os volumes de agora como um modo" @click="nomeando = true"><Icone nome="mais" :tamanho="14" /></button></template>
      <form v-else @submit.prevent="guardar"><input v-model="nome" type="text" maxlength="24" spellcheck="false" placeholder="Nome do modo" aria-label="Nome do modo" autofocus @keydown.esc.stop="nomeando = false" /><button :disabled="!nome.trim()">Guardar</button></form>
    </article>
  </div>
</template>

<style>
.mixer .apps-som { flex: 0 1 auto; min-height: 60px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.app-som { display: grid; grid-template-columns: 34px 1fr; gap: 0 10px; padding: 4px 0 }
.app-som > div { min-width: 0 }
.app-som > ul { grid-column: 1 / -1 }
.app-som .icone-som { display: grid; place-items: center; align-self: center; width: 34px; height: 34px; border-radius: var(--raio-campo); background: none }
.app-som .icone-som:hover { background: var(--botao) }
.app-som header { display: flex; align-items: center; gap: 8px; height: 20px }
.app-som header b { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.app-som.mudo header b { color: var(--texto-2) }
.app-som .faixa { min-height: 24px }
.app-som .mandar { flex: none; width: 24px; height: 20px; margin-left: auto; border-radius: var(--raio-chave); background: none; opacity: 0 }
.app-som:is(:hover, :focus-within) .mandar, .app-som .mandado { opacity: 1 }
.app-som .mandar:hover { background: var(--botao) }
.app-som .mandado { color: var(--ligado) }
.som .escolhida { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.outra-saida { margin-top: 6px; padding-top: 4px; border-top: 1px solid var(--separador) }
.outra-saida small { flex: none; max-width: 110px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--texto-2) }
.tocando { display: flex; flex: none; align-items: flex-end; gap: 2px; height: 11px }
.tocando s { width: 2.5px; height: 100%; border-radius: 1px; background: var(--ligado); transform: scaleY(calc(0.2 + var(--n) * 0.8)); transform-origin: bottom; transition: transform 0.14s linear }
.tocando s:nth-child(1) { transform: scaleY(calc(0.2 + var(--n) * 0.5)) }
.tocando s:nth-child(3) { transform: scaleY(calc(0.2 + var(--n) * 0.35)) }
.com-nivel { position: relative; display: flex; flex: 1; min-width: 0 }
.com-nivel i { position: absolute; left: 0; right: 0; bottom: 3px; height: 2px; border-radius: 1px; background: var(--ligado); transform-origin: left; transition: transform 0.14s linear; pointer-events: none }
.modos-som { display: flex; flex-wrap: wrap; gap: 6px; padding: 10px }
.modos-som button { flex: 1 1 auto; width: auto; max-width: 150px; height: 32px; padding: 0 10px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); border-radius: var(--raio-campo) }
.modos-som .so-icone { flex: none; width: 32px; padding: 0 }
.modos-som .usado { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.modos-som form { display: flex; flex: 1; gap: 6px }
.modos-som form button { flex: none }
.modos-som input { flex: 1; min-width: 0; height: 32px; padding: 0 12px; border: 0; outline: 0; font: inherit; color: var(--texto); border-radius: var(--raio-campo); background: var(--campo); user-select: text }
</style>
