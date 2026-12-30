<script setup lang="ts">
// O que pesava em qualquer momento guardado. Clicar no gráfico mostra quem pesava ali; arrastar escolhe um trecho.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import { pulsoGrafico, pulsoGuardado, pulsoTrecho, type PontoDoHistorico } from "../ponte";
import { bytes, dizer, num, pct, porSegundo } from "./estado";
import Grafico from "./Grafico.vue";
import Tabela, { type Coluna } from "./Tabela.vue";
const faixas = [{ s: 300, nome: "5 min" }, { s: 3600, nome: "1 hora" }, { s: 21600, nome: "6 horas" }, { s: 86400, nome: "1 dia" }, { s: 604800, nome: "7 dias" }, { s: 2592000, nome: "30 dias" }];
const medidas = [{ id: 0, nome: "Processador", cor: "cpu" }, { id: 1, nome: "Memória", cor: "mem" }, { id: 3, nome: "Discos", cor: "disco" }, { id: 4, nome: "Rede", cor: "rede" }, { id: 2, nome: "Placa de vídeo", cor: "gpu" }, { id: 6, nome: "Temperatura", cor: "disco" }, { id: 8, nome: "Energia", cor: "cpu" }];
const agora = () => Math.floor(Date.now() / 1000), faixa = ref(3600), fim = ref(agora()), aoVivo = ref(true), medida = ref(0), pontos = ref<(PontoDoHistorico | null)[]>([]), corte = ref<[number, number] | null>(null), quem = ref<{ id: string; nome: string; cpu: number; pico: number; mem: number }[]>([]), ordem = ref("cpu"), desce = ref(true), guardado = ref<{ dias: number; bytes: number; desde: number | null }>(), mouse = ref<number | null>(null), qual = ref("");
const de = computed(() => fim.value - faixa.value), cor = computed(() => medidas.find((m) => m.id === medida.value)!), quantos = computed(() => Math.min(360, faixa.value / 5));
let vez = 0;
async function ler() {
  if (!config.value.pulso.historico && !guardado.value?.dias) { guardado.value = await pulsoGuardado().catch(() => undefined); if (!guardado.value?.dias) return; }
  const eu = ++vez;
  if (aoVivo.value) fim.value = agora();
  const g = await pulsoGrafico(de.value, fim.value, quantos.value).catch((e) => { dizer(e); return pontos.value; });
  if (eu === vez) pontos.value = g;
}
async function lerQuem() { const [a, b] = corte.value ?? [Math.max(de.value, fim.value - Math.max(60, faixa.value / 60)), fim.value]; quem.value = (await pulsoTrecho(a, b).catch(() => [])).map((q) => ({ ...q, id: q.nome })); }
watch([faixa, () => config.value.pulso.historico], async () => { corte.value = null; await ler(); await lerQuem(); });
watch(corte, lerQuem);
let bate = 0;
onMounted(async () => { guardado.value = await pulsoGuardado().catch(() => undefined); await ler(); await lerQuem(); bate = window.setInterval(async () => { if (aoVivo.value && document.visibilityState === "visible" && faixa.value <= 21600) { await ler(); if (!corte.value) await lerQuem(); } }, 5000); });
onBeforeUnmount(() => clearInterval(bate));
function andar(n: number) { fim.value = Math.min(agora(), fim.value + n * faixa.value * 0.5); aoVivo.value = fim.value >= agora() - 10; corte.value = null; void ler().then(lerQuem); }
const voltar = () => { aoVivo.value = true; corte.value = null; void ler().then(lerQuem); };

const valores = computed(() => pontos.value.map((p) => (p ? p[medida.value] : null))), max = computed(() => (medida.value < 3 || medida.value === 6 ? 100 : medida.value === 8 ? Math.max(100, ...valores.value.map((v) => v ?? 0)) * 1.1 : Math.max(1000, ...valores.value.map((v) => v ?? 0)) * 1.1));
const mostra = (p: PontoDoHistorico) => { const v = p[medida.value]; if (medida.value === 6) return [v !== null && `${num(v)} °C`, p[7] !== null && `placa de vídeo ${num(p[7])} °C`].filter(Boolean).join(", ") || "Nada guardado aqui"; return v === null ? "Nada guardado aqui" : medida.value === 8 ? `${num(v)} W` : medida.value < 3 ? pct(v) : porSegundo(v * 1024); };
const tracejada = computed<0 | 5 | 7>(() => (medida.value === 6 ? 7 : medida.value === 0 && faixa.value > 3600 ? 5 : 0)), semCpu = computed(() => medida.value > 5 && pontos.value.some(Boolean) && valores.value.every((v) => v === null));
const hora = (t: number, inteira = false) => new Date(t * 1000).toLocaleString("pt-BR", { ...(faixa.value > 86400 || inteira ? { day: "2-digit", month: "2-digit" } : {}), hour: "2-digit", minute: "2-digit", ...(faixa.value <= 3600 && !inteira ? { second: "2-digit" } : {}) });
const marcas = computed(() => [0, 1, 2, 3, 4].map((i) => hora(de.value + (faixa.value * i) / 4)));
// Arrastar escolhe um trecho; clicar, o ponto debaixo do mouse.
const area = ref<HTMLElement>(); let comeco: number | null = null;
const parte = (e: PointerEvent) => { const r = area.value!.getBoundingClientRect(); return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)); };
const tempo = (x: number) => de.value + x * faixa.value;
function desceu(e: PointerEvent) { if (e.button) return; area.value!.setPointerCapture(e.pointerId); comeco = parte(e); }
function passou(e: PointerEvent) { const x = parte(e); mouse.value = x; if (comeco !== null && Math.abs(x - comeco) > 0.01) corte.value = [tempo(Math.min(x, comeco)), tempo(Math.max(x, comeco))]; }
function soltou(e: PointerEvent) { if (comeco === null) return; const x = parte(e); if (Math.abs(x - comeco) <= 0.01) { const passo = Math.max(5, faixa.value / quantos.value); corte.value = [tempo(x) - passo, tempo(x) + passo]; } comeco = null; aoVivo.value = false; }
const embaixo = computed(() => { if (mouse.value === null) return null; const p = pontos.value[Math.min(pontos.value.length - 1, Math.floor(mouse.value * pontos.value.length))]; return { t: hora(tempo(mouse.value)), v: p ? mostra(p) : "Nada guardado aqui" }; });
const colunas: Coluna[] = [{ id: "nome", nome: "Programa", largura: "minmax(180px, 1fr)" }, { id: "cpu", nome: "Processador", largura: "110px", num: true }, { id: "pico", nome: "Maior uso", largura: "100px", num: true }, { id: "mem", nome: "Memória", largura: "100px", num: true }];
const linhas = computed(() => { const s = desce.value ? -1 : 1, k = ordem.value as "nome" | "cpu" | "pico" | "mem"; return [...quem.value].sort((a, b) => (a[k] < b[k] ? -s : a[k] > b[k] ? s : 0)); });
const lugar = (t: number) => `${((t - de.value) / faixa.value) * 100}%`;
</script>

<template>
  <div v-if="!config.pulso.historico && !guardado?.dias" class="sem-historico"><Icone nome="relogio" :tamanho="34" /><h2>O histórico está desligado</h2><p>Ligado, ele anota a cada 5 segundos o quanto o PC trabalhou e quais programas mais pesavam, só pelo nome. Aí dá para saber o que travou o PC às três da tarde. Fica só neste PC.</p><button class="principal" @click="mudar({ pulso: { historico: true } })">Ligar o histórico</button></div>
  <template v-else>
    <div class="faixa-pulso"><div class="opcoes-pulso" role="radiogroup" aria-label="Medida"><button v-for="m in medidas" :key="m.id" role="radio" :aria-checked="medida === m.id" @click="medida = m.id"><i class="bolinha" :style="{ background: `var(--cor-${m.cor})` }" />{{ m.nome }}</button></div><span class="estica" /><div class="opcoes-pulso" role="radiogroup" aria-label="Quanto tempo"><button v-for="f in faixas" :key="f.s" role="radio" :aria-checked="faixa === f.s" @click="faixa = f.s">{{ f.nome }}</button></div></div>
    <div class="historico-pulso">
      <section :style="{ '--cor': `var(--cor-${cor.cor})` }">
        <div ref="area" class="desenho" @pointerdown="desceu" @pointermove="passou" @pointerup="soltou" @pointerleave="mouse = null"><Grafico grade :nome="`${cor.nome} no período`" :valores="valores" :outra="tracejada > 0 ? pontos.map((p) => p && p[tracejada]) : undefined" :max="max" /><i v-if="corte" class="corte" :style="{ left: lugar(corte[0]), right: `calc(100% - ${lugar(corte[1])})` }" /><i v-if="mouse !== null" class="fio" :style="{ left: `${mouse * 100}%` }" /><span v-if="embaixo" class="balao-pulso" :style="mouse! > 0.8 ? { right: `${(1 - mouse!) * 100}%` } : { left: `${mouse! * 100}%` }">{{ embaixo.t }}<b>{{ embaixo.v }}</b></span></div>
        <div class="horas"><span v-for="(m, i) in marcas" :key="i">{{ m }}</span></div>
        <div class="faixa-pulso"><button class="so-icone" aria-label="Voltar no tempo" @click="andar(-1)"><Icone nome="esquerda" /></button><button class="so-icone" aria-label="Avançar no tempo" :disabled="aoVivo" @click="andar(1)"><Icone nome="direita" /></button><button v-if="!aoVivo" class="com-nome" @click="voltar">Voltar para agora</button><span class="fraco">{{ semCpu ? "Para guardar a do processador, ligue o modo administrador e a temperatura nas configurações. " : "" }}{{ medida === 6 ? "A tracejada é a placa de vídeo. " : tracejada > 0 ? "A linha tracejada é o maior uso. " : "" }}{{ config.pulso.historico ? "" : "O histórico está desligado, e isto é o que ficou guardado." }}</span><span class="estica" /><span v-if="guardado?.desde" class="fraco">Guardado desde {{ new Date(guardado.desde * 1000).toLocaleDateString("pt-BR") }}, {{ bytes(guardado.bytes) }}</span></div>
      </section>
      <Tabela :nome="corte ? 'Quem pesava no trecho' : 'Quem pesa agora'" :linhas="linhas" :colunas="[{ ...colunas[0], total: corte ? `${hora(corte[0], true)} a ${hora(corte[1], true)}` : aoVivo ? 'Agora há pouco' : 'No fim do período' }, ...colunas.slice(1)]" :ordem="ordem" :desce="desce" :escolhida="qual" vazia="Nada guardado neste trecho." @ordenar="(c) => { desce = ordem === c ? !desce : c !== 'nome'; ordem = c; }" @escolher="(q) => (qual = q.id)"><template #default="{ l }"><span>{{ l.nome }}</span><span class="num">{{ pct(l.cpu) }}</span><span class="num fraco">{{ pct(l.pico) }}</span><span class="num">{{ l.mem < 1 ? num(0) : bytes(l.mem * 2 ** 20) }}</span></template></Tabela>
    </div>
  </template>
</template>

<style>
.historico-pulso { display: grid; grid-template-rows: minmax(0, 1.1fr) minmax(0, 1fr); gap: 8px }
.historico-pulso > section { display: grid; grid-template-rows: minmax(0, 1fr) auto auto; gap: 6px; min-height: 0; padding: 12px; border-radius: var(--raio-campo); background: var(--campo) }
.historico-pulso .desenho { position: relative; min-height: 0; cursor: crosshair; touch-action: none }
.historico-pulso .desenho svg { position: absolute; inset: 0; border-radius: 6px; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--cor) 40%, transparent) }
.historico-pulso .corte { position: absolute; top: 0; bottom: 0; min-width: 3px; background: var(--botao-foco); border-inline: 1px solid var(--ligado); pointer-events: none }
.historico-pulso .fio { position: absolute; top: 0; bottom: 0; width: 1px; background: var(--texto-2); pointer-events: none }
.balao-pulso { position: absolute; top: 8px; display: flex; gap: 10px; margin: 0 8px; padding: 5px 10px; font-size: var(--letra-2); white-space: nowrap; border-radius: 8px; background: var(--menu-fundo); pointer-events: none }
.historico-pulso .horas { display: flex; justify-content: space-between; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.opcoes-pulso .bolinha { width: 8px; height: 8px; border-radius: 50% }
.opcoes-pulso button:has(.bolinha) { display: flex; align-items: center; gap: 7px }
.sem-historico { display: grid; place-content: center; justify-items: center; gap: 12px; text-align: center; color: var(--texto-2) }
.sem-historico h2 { font: var(--peso-titulo) var(--letra-titulo)/24px var(--fonte-titulo); color: var(--texto) }
.sem-historico p { max-width: 460px; line-height: 1.5 }
.sem-historico button { width: auto; height: 34px; padding: 0 18px; border-radius: var(--raio-campo); background: var(--ligado); color: var(--no-ligado) }
</style>
