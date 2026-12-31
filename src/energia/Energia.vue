<script setup lang="ts">
// Modo do Windows, tempo da tela, manter acordado e desligar mais tarde. O que muda aqui é a configuração do próprio Windows.
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import { opcoesEnergia } from "../energia";
import Icone, { type NomeIcone } from "../Icone.vue";
import { energiaMudar, paginaAbrir, planoLer, planoMudar, type EstadoDaEnergia } from "../ponte";

const raiz = ref<HTMLElement>(), embaixo = location.hash.endsWith("-baixo");
usarPainel(raiz);
const estado = ref<EstadoDaEnergia>(), erro = ref(""), aberto = ref<"" | "tela" | "sono" | "planos">("");
let pausa = 0;
async function ler() { const e = await planoLer().catch((x) => { erro.value = String(x); return undefined; }); if (e && performance.now() >= pausa) estado.value = e; }
void esperar(ler());
const bate = window.setInterval(ler, 1000);
onBeforeUnmount(() => clearInterval(bate));

async function trocar(qual: string, valor: string | number, ja?: Partial<EstadoDaEnergia>) {
  erro.value = "";
  // Na tela muda na hora; o Windows confirma logo depois.
  if (ja && estado.value) { estado.value = { ...estado.value, ...ja }; pausa = performance.now() + 700; }
  await planoMudar(qual, String(valor)).catch((e) => { erro.value = String(e); pausa = 0; });
  void ler();
}
const modos: { id: EstadoDaEnergia["modo"]; nome: string; icone: NomeIcone }[] = [{ id: "economia", nome: "Economia", icone: "energia" }, { id: "equilibrado", nome: "Equilibrado", icone: "painel" }, { id: "desempenho", nome: "Desempenho", icone: "pulso" }];
const tempos = [60, 180, 300, 600, 900, 1800, 3600, 7200, 0];
const dizer = (s: number | null) => (s === null ? "" : !s ? "nunca" : s < 60 ? `${s} s` : s < 3600 ? `${Math.round(s / 60)} min` : `${+(s / 3600).toFixed(1).replace(/\.0$/, "")} h`.replace(".", ","));
const resta = (ms: number | null) => { if (ms === null) return ""; const m = Math.ceil(ms / 60000); return ms < 60000 ? `${Math.ceil(ms / 1000)} s` : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ""}`; };
const acordados = [{ v: 60, nome: "1 h" }, { v: 180, nome: "3 h" }, { v: "sempre", nome: "Sempre" }], depois = [{ v: 30, nome: "30 min" }, { v: 60, nome: "1 h" }, { v: 120, nome: "2 h" }];
const atual = computed(() => estado.value?.planos.find((p) => p.atual));
const gasto = computed(() => { const e = estado.value; if (!e) return []; return [e.cpu !== null && ["Processador", `${Math.round(e.cpu)} W`], e.placa !== null && ["Placa de vídeo", `${Math.round(e.placa)} W`]].filter((x): x is [string, string] => !!x); });
const fonte = computed(() => (estado.value?.bateria && !estado.value.bateria.carregando ? "na bateria" : ""));
</script>

<template>
  <div ref="raiz" class="coluna energia" :class="{ embaixo }" @contextmenu.prevent>
    <article v-if="estado?.bateria" class="placa carga" data-cartao>
      <Icone nome="bateria" :tamanho="22" /><b>{{ estado.bateria.nivel }}%</b>
      <small>{{ estado.bateria.carregando ? "Na tomada" : estado.bateria.faltam ? `Dura mais ${resta(estado.bateria.faltam * 1000)}` : "Na bateria" }}</small>
      <i><s :style="{ transform: `scaleX(${estado.bateria.nivel / 100})` }" /></i>
    </article>

    <article v-if="estado" class="placa" data-cartao>
      <div v-if="estado.modo" class="modos-energia" role="radiogroup" aria-label="Modo de energia">
        <button v-for="m in modos" :key="m.id" role="radio" :aria-checked="estado.modo === m.id" @click="trocar('modo', m.id, { modo: m.id })"><Icone :nome="m.icone" :tamanho="18" />{{ m.nome }}</button>
      </div>
      <template v-if="estado.planos.length > 1">
        <button class="linha-energia" :aria-expanded="aberto === 'planos'" @click="aberto = aberto === 'planos' ? '' : 'planos'"><span>Plano</span><b>{{ atual?.nome }}</b><Icone :nome="aberto === 'planos' ? 'cima' : 'baixo'" :tamanho="12" /></button>
        <div v-if="aberto === 'planos'" class="opcoes-energia"><button v-for="p in estado.planos" :key="p.id" :aria-pressed="p.atual" @click="aberto = ''; trocar('plano', p.id)">{{ p.nome }}</button></div>
      </template>
      <template v-for="[q, nome] in ([['tela', 'Apagar a tela'], ['sono', 'Suspender o PC']] as const)" :key="q">
        <button v-if="estado[q] !== null" class="linha-energia" :aria-expanded="aberto === q" @click="aberto = aberto === q ? '' : q"><span>{{ nome }} <small v-if="fonte">{{ fonte }}</small></span><b>{{ dizer(estado[q]) }}</b><Icone :nome="aberto === q ? 'cima' : 'baixo'" :tamanho="12" /></button>
        <div v-if="aberto === q" class="opcoes-energia"><button v-for="t in tempos" :key="t" :aria-pressed="estado[q] === t" @click="aberto = ''; trocar(q, t, { [q]: t })">{{ dizer(t) }}</button></div>
      </template>
      <p v-if="gasto.length" class="fraco gasto"><span v-for="[n, w] in gasto" :key="n">{{ n }} <b>{{ w }}</b></span></p>
      <p v-if="erro" class="fraco">{{ erro }}</p>
    </article>

    <article v-if="estado" class="placa" data-cartao>
      <h3>Manter acordado<small v-if="estado.acordado">{{ estado.acordadoFalta === null ? "até você desligar" : `mais ${resta(estado.acordadoFalta)}` }}</small></h3>
      <div class="opcoes-energia">
        <button v-if="estado.acordado" class="parar" @click="trocar('acordado', 'nao', { acordado: false })">Deixar dormir</button>
        <template v-else><button v-for="a in acordados" :key="a.nome" @click="trocar('acordado', a.v)">{{ a.nome }}</button></template>
      </div>
      <h3>Desligar mais tarde<small v-if="estado.agendado">em {{ resta(estado.agendadoFalta) }}</small></h3>
      <div class="opcoes-energia">
        <button v-if="estado.agendado" class="parar" @click="trocar('desligar', 'nao', { agendado: null })">Cancelar</button>
        <template v-else><button v-for="d in depois" :key="d.nome" @click="trocar('desligar', d.v)">{{ d.nome }}</button></template>
      </div>
    </article>

    <article class="rodape placa" data-cartao>
      <button aria-label="Bloquear" title="Bloquear" @click="energiaMudar('bloquear')"><Icone nome="cadeado" :tamanho="16" /></button>
      <button v-for="o in opcoesEnergia" :key="o.acao" :aria-label="o.nome" :title="o.nome" @click="energiaMudar(o.acao)"><Icone :nome="o.icone" :tamanho="16" /></button>
      <i /><button aria-label="Energia nas Configurações do Windows" title="Energia nas Configurações do Windows" @click="paginaAbrir('energia')"><Icone nome="engrenagem" :tamanho="18" /></button>
    </article>
  </div>
</template>

<style>
.energia > .placa:not(.rodape) { padding: 12px 14px }
.energia .carga { display: grid; grid-template-columns: auto auto 1fr; align-items: center; gap: 8px }
.energia .carga b { font-size: 18px; font-weight: 600; font-variant-numeric: tabular-nums }
.energia .carga small { justify-self: end; font-size: var(--letra-2); color: var(--texto-2) }
.energia .carga i { grid-column: 1 / -1; height: 5px; border-radius: 3px; overflow: hidden; background: var(--apagado) }
.energia .carga s { display: block; height: 100%; background: var(--ligado); transform-origin: left }
.modos-energia { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; margin-bottom: 8px }
.modos-energia button { display: grid; gap: 5px; width: auto; height: 58px; font-size: var(--letra-2); border-radius: var(--raio-campo) }
.modos-energia [aria-checked="true"], .opcoes-energia [aria-pressed="true"], .opcoes-energia .parar { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.linha-energia { display: flex; align-items: center; gap: 8px; width: 100%; height: 34px; padding: 0 8px; border-radius: var(--raio-campo); background: none }
.linha-energia:hover { background: var(--botao) }
.linha-energia:active { scale: 1 }
.linha-energia span { flex: 1; text-align: left }
.linha-energia small { color: var(--texto-2); font-size: var(--letra-2) }
.linha-energia b { font-weight: 600; font-variant-numeric: tabular-nums }
.opcoes-energia { display: flex; flex-wrap: wrap; gap: 6px; padding: 2px 0 6px }
.opcoes-energia button { flex: 1 0 auto; width: auto; min-width: 64px; height: 32px; padding: 0 10px; border-radius: var(--raio-campo) }
.energia .gasto { display: flex; gap: 14px; padding: 6px 8px 0 }
.energia .gasto b { color: var(--texto); font-weight: 600; font-variant-numeric: tabular-nums }
.energia h3 { display: flex; justify-content: space-between; align-items: baseline; margin: 2px 0 6px; font-size: var(--letra); font-weight: 600 }
.energia h3 small { font-weight: 400; font-size: var(--letra-2); color: var(--texto-2) }
.energia .rodape { justify-content: flex-start }
.energia .rodape button:first-child { display: grid; flex: none; justify-content: center; width: 34px; padding: 0; place-items: center }
.energia .rodape i { flex: 1 }
</style>
