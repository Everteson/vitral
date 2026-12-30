<script setup lang="ts">
// Cada peça do PC: o último minuto, os números de agora, quem mais usa e a ficha completa.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { pulsoPecas, pulsoPortas, type Pecas, type PortaAberta } from "../ponte";
import { icone, leitura, mostrarProcesso, num, passado } from "./estado";
import Grafico from "./Grafico.vue";
import { pecasDe } from "./pecas";
const pecas = ref<Pecas>(), portas = ref<PortaAberta[]>(), qual = ref("cpu"), porNucleo = ref(false);
const pc = computed(() => leitura.value!.pc), lista = computed(() => pecasDe(leitura.value!, pecas.value, passado.value, portas.value)), atual = computed(() => lista.value.find((p) => p.id === qual.value) ?? lista.value[0]);
// O espaço livre e o endereço da rede mudam, mas devagar.
const reler = () => { if (document.visibilityState !== "visible") return; void pulsoPecas().then((p) => (pecas.value = p), () => {}); if (qual.value === "rede") void pulsoPortas().then((p) => (portas.value = p), () => {}); };
let relogio = 0;
onMounted(() => { reler(); relogio = window.setInterval(reler, 5000); });
onBeforeUnmount(() => clearInterval(relogio));
watch(qual, reler);
</script>

<template>
  <div class="desempenho">
    <div class="pecas" role="tablist" aria-label="Peças"><button v-for="p in lista" :key="p.id" role="tab" :aria-selected="p.id === atual.id" :style="{ '--cor': `var(--cor-${p.cor})` }" @click="qual = p.id"><span><b>{{ p.nome }}</b><small>{{ p.sobre }}</small><small>{{ p.agora }}</small></span><Grafico :nome="p.nome" :valores="passado.map(p.valor)" :max="p.max" :cabem="61" /></button></div>
    <section :key="atual.id" :style="{ '--cor': `var(--cor-${atual.cor})` }">
      <header><h2>{{ atual.nome }}</h2><span class="fraco">{{ atual.sobre }}</span><div v-if="atual.id === 'cpu'" class="opcoes-pulso" role="radiogroup" aria-label="Gráfico"><button role="radio" :aria-checked="!porNucleo" @click="porNucleo = false">Tudo junto</button><button role="radio" :aria-checked="porNucleo" @click="porNucleo = true">Por núcleo</button></div></header>
      <div v-if="atual.id === 'cpu' && porNucleo" class="nucleos"><figure v-for="(u, i) in pc.nucleos" :key="i"><Grafico :nome="`Núcleo ${i + 1}`" :valores="passado.map((m) => m.nucleos[i] ?? 0)" :cabem="61" /><figcaption>{{ num(u) }}%</figcaption></figure></div>
      <figure v-else class="grande"><Grafico grade :nome="`${atual.nome} no último minuto`" :valores="passado.map(atual.valor)" :outra="atual.outra && passado.map(atual.outra)" :max="atual.max" :cabem="61" /><figcaption><span>Últimas 60 leituras</span><span v-if="atual.legenda" class="legenda-pulso"><i />{{ atual.legenda[0] }}<i class="outra" />{{ atual.legenda[1] }}</span><span>{{ atual.teto }}</span></figcaption></figure>
      <div v-if="atual.partes" class="partes"><div class="barra" role="img" :aria-label="atual.partes.map((p) => `${p.nome}: ${p.texto}`).join(', ')"><i v-for="p in atual.partes" :key="p.nome" :style="{ flexGrow: p.valor }" /></div><ul><li v-for="p in atual.partes" :key="p.nome"><i />{{ p.nome }}<b>{{ p.texto }}</b></li></ul></div>
      <div class="colunas-peca">
        <div><h3>Agora</h3><dl><div v-for="[n, v] in atual.fatos" :key="n"><dt>{{ n }}</dt><dd>{{ v }}</dd></div></dl></div>
        <div v-if="atual.quem" class="quem"><h3>{{ atual.quem.titulo }}</h3><ol v-if="atual.quem.lista.length"><li v-for="q in atual.quem.lista" :key="q.nome + q.pid"><button title="Ver na lista de processos" @click="mostrarProcesso(q.pid)"><IconeApp v-if="q.exe" :id="icone(q.exe)" :tamanho="18" /><Icone v-else nome="engrenagem" :tamanho="18" /><span class="nome">{{ q.nome }}</span><b>{{ q.valor }}</b></button></li></ol><p v-else-if="!atual.quem.falta" class="fraco">Ninguém agora.</p><p v-if="atual.quem.falta" class="fraco">{{ atual.quem.falta }}</p></div>
      </div>
      <div v-if="atual.saude" class="saude" :class="{ ruim: atual.saude.ruim }"><h3>Saúde</h3><p><b>{{ atual.saude.estado }}</b>{{ atual.saude.texto }}</p><dl><div v-for="[n, v] in atual.saude.fatos" :key="n"><dt>{{ n }}</dt><dd>{{ v }}</dd></div></dl></div>
      <div v-if="atual.tabela" class="ficha"><h3>{{ atual.tabela.titulo }}</h3><table><thead><tr><th v-for="c in atual.tabela.colunas" :key="c">{{ c }}</th></tr></thead><tbody><tr v-for="(l, i) in atual.tabela.linhas" :key="i"><td v-for="(c, k) in l" :key="k">{{ c }}</td></tr></tbody></table></div>
      <div v-if="atual.ficha.length" class="ficha"><h3>Ficha</h3><dl class="linhas"><div v-for="[n, v] in atual.ficha" :key="n + v"><dt>{{ n }}</dt><dd>{{ v }}</dd></div></dl></div>
    </section>
  </div>
</template>

<style>
.desempenho { display: grid; grid-template-columns: 268px minmax(0, 1fr); gap: 8px }
.desempenho .pecas { display: grid; align-content: start; gap: 4px; overflow: hidden auto; scrollbar-width: thin }
.desempenho .pecas button { display: grid; grid-template-columns: minmax(0, 1fr) 76px; place-items: center stretch; gap: 10px; width: 100%; height: 70px; padding: 8px 10px 8px 14px; border-radius: var(--raio-campo); background: none; box-shadow: none; text-align: left }
.desempenho .pecas button:hover { background: var(--campo) }
.desempenho .pecas [aria-selected="true"] { background: var(--botao) }
.desempenho .pecas :is(b, small) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.desempenho .pecas b { font-weight: 500 }
.desempenho .pecas small { font-size: var(--letra-2); line-height: 17px; color: var(--texto-2) }
.desempenho .pecas svg { height: 40px; border-radius: 4px; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--cor) 45%, transparent) }
.desempenho section { display: flex; flex-direction: column; gap: 16px; min-height: 0; padding: 14px 18px; overflow: hidden auto; border-radius: var(--raio-campo); background: var(--campo); scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.desempenho section > * { flex: none }
.desempenho header { display: flex; align-items: center; gap: 14px; min-height: 32px }
.desempenho header .fraco { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.desempenho h2 { font: var(--peso-titulo) 20px/28px var(--fonte-titulo); white-space: nowrap }
.desempenho h3 { margin: 0 0 8px; font: 500 var(--letra-2)/16px var(--fonte); color: var(--texto-2) }
.desempenho .grande { display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 6px; height: clamp(170px, 34vh, 420px) }
.desempenho .grande svg { border-radius: 6px; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--cor) 50%, transparent) }
.desempenho .grande figcaption { display: flex; justify-content: space-between; gap: 16px; font-size: var(--letra-2); color: var(--texto-2) }
.legenda-pulso { display: flex; align-items: center; gap: 6px }
.legenda-pulso i { width: 18px; border-top: 2px solid var(--cor) }
.legenda-pulso .outra { margin-left: 10px; border-top-style: dashed }
.desempenho .nucleos { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-rows: minmax(0, 1fr); gap: 8px; height: clamp(210px, 38vh, 460px) }
.desempenho .nucleos figure { position: relative; min-height: 0; border-radius: 6px; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--cor) 35%, transparent) }
.desempenho .nucleos figcaption { position: absolute; top: 4px; left: 8px; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.desempenho .partes .barra { display: flex; gap: 2px; height: 14px; overflow: hidden; border-radius: 4px }
.desempenho .partes .barra i { flex: 0 0 0; min-width: 2px }
.desempenho .partes ul { display: flex; flex-wrap: wrap; gap: 6px 20px; margin: 8px 0 0; padding: 0; list-style: none; font-size: var(--letra-2); color: var(--texto-2) }
.desempenho .partes li { display: flex; align-items: center; gap: 7px }
.desempenho .partes li i { width: 9px; height: 9px; border-radius: 2px }
.desempenho .partes b { font-weight: 500; color: var(--texto); font-variant-numeric: tabular-nums }
.desempenho .partes i { background: var(--cor) }
.desempenho .partes :nth-child(2):is(i), .desempenho .partes li:nth-child(2) i { background: color-mix(in srgb, var(--cor) 72%, transparent) }
.desempenho .partes :nth-child(3):is(i), .desempenho .partes li:nth-child(3) i { background: color-mix(in srgb, var(--cor) 50%, transparent) }
.desempenho .partes :nth-child(4):is(i), .desempenho .partes li:nth-child(4) i { background: color-mix(in srgb, var(--cor) 28%, transparent) }
.desempenho .partes :nth-child(5):is(i), .desempenho .partes li:nth-child(5) i { background: var(--botao) }
.desempenho .partes li:nth-child(n) > i { flex: none }
.desempenho .colunas-peca { display: grid; grid-template-columns: minmax(0, 1fr) minmax(220px, 300px); gap: 16px 28px }
.desempenho dl { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 10px 18px }
.desempenho dt { font-size: var(--letra-2); color: var(--texto-2) }
.desempenho dd { margin: 0; font-size: 16px; font-variant-numeric: tabular-nums }
.desempenho .quem ol { display: grid; gap: 2px; margin: 0 -8px; padding: 0; list-style: none }
.desempenho .quem li button { display: flex; align-items: center; justify-content: flex-start; gap: 9px; width: 100%; height: 30px; padding: 0 8px; border-radius: calc(var(--raio-campo) - 4px); background: none; box-shadow: none; text-align: left }
.desempenho .quem li button:hover { background: var(--botao) }
.desempenho .quem .nome { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.desempenho .quem li b { font-weight: 500; font-variant-numeric: tabular-nums }
.desempenho .quem li svg { flex: none }
.desempenho .quem p { margin: 6px 0 0; font-size: var(--letra-2) }
.desempenho .saude p { margin: 0 0 12px; color: var(--texto-2) }
.desempenho .saude p b { margin-right: 10px; padding: 2px 9px; font-weight: 500; border-radius: 10px; background: var(--botao); color: var(--texto) }
.desempenho .ruim p b { background: color-mix(in srgb, var(--alerta) 45%, transparent) }
.desempenho .linhas { grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0 28px }
.desempenho .linhas > div { display: flex; align-items: baseline; justify-content: space-between; gap: 16px; padding: 7px 0; border-bottom: 1px solid var(--separador) }
.desempenho .linhas dt { flex: none }
.desempenho .linhas dd { font-size: inherit; text-align: right; overflow-wrap: anywhere; user-select: text }
.desempenho table { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums }
.desempenho th { font-weight: 400; font-size: var(--letra-2); color: var(--texto-2) }
.desempenho :is(th, td) { padding: 7px 14px 7px 0; border-bottom: 1px solid var(--separador); text-align: left }
.desempenho td { user-select: text }
@media (max-width: 900px) { .desempenho { grid-template-columns: 216px minmax(0, 1fr) } .desempenho .colunas-peca { grid-template-columns: minmax(0, 1fr) } }
</style>
