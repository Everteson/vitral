<script setup lang="ts">
// À direita da lista: as peças do PC, ou os detalhes de quem está escolhido.
import { computed, ref, watch } from "vue";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { pulsoDetalhes, pulsoMostrar, pulsoPecas, type DetalhesDoProcesso, type Pecas } from "../ponte";
import { bytes, dizer, duracao, escolhido, icone, leitura, num, velocidade } from "./estado";
import { fecharJanelas, mexer } from "./menu";
import type { Item } from "./Processos.vue";

const props = defineProps<{ item?: Item }>();
defineEmits<{ encerrar: [] }>();
const pecas = ref<Pecas>(), det = ref<DetalhesDoProcesso | null>(null);
void pulsoPecas().then((p) => (pecas.value = p), () => {});
const dono = computed(() => props.item?.ps.reduce((a, p) => (p.criado < a.criado ? p : a)));
const qual = computed(() => dono.value && `${dono.value.pid}:${dono.value.criado}`);
async function ler() { const p = dono.value, q = qual.value; if (!p) return void (det.value = null); const d = await pulsoDetalhes(p.pid, p.criado).catch(() => null); if (q === qual.value) det.value = d; }
watch(qual, () => { det.value = null; void ler(); }, { immediate: true });
const prioridades = [["alta", "Alta"], ["acima", "Acima do normal"], ["normal", "Normal"], ["abaixo", "Abaixo do normal"], ["baixa", "Baixa"]];
const mudarPrioridade = async (v: string) => { if (props.item) await mexer({ ...props.item, ps: dono.value ? [dono.value] : [] }, "prioridade", v); await ler(); };
const eficiencia = async (sim: boolean) => { if (props.item) await mexer(props.item, "eficiencia", sim ? "sim" : "nao"); await ler(); };
const pc = computed(() => leitura.value?.pc), titulos = computed(() => props.item?.ps.flatMap((p) => p.janelas ?? []) ?? []);
</script>

<template>
  <aside class="lado-pulso">
    <template v-if="item">
      <header><IconeApp v-if="item.exe" :id="icone(item.exe)" :tamanho="32" /><Icone v-else nome="engrenagem" :tamanho="28" /><div><h2>{{ item.nome }}</h2><small>{{ det?.empresa || item.sub }}</small></div><button aria-label="Fechar os detalhes" @click="escolhido = ''"><Icone nome="fechar" :tamanho="12" /></button></header>
      <div class="botoes"><button class="perigo" :disabled="det?.doWindows" @click="$emit('encerrar')"><Icone :nome="det && !det.posso && !det.doWindows ? 'cadeado' : 'fechar'" :tamanho="13" />Encerrar</button><button v-if="titulos.length" @click="fecharJanelas(item)">Fechar janela</button></div>
      <p v-if="det?.doWindows" class="nota">É uma peça do Windows. Sem ela o PC cai, então não dá para encerrar.</p>
      <dl>
        <template v-if="titulos.length"><dt>{{ titulos.length > 1 ? "Janelas" : "Janela" }}</dt><dd v-for="(t, k) in titulos.slice(0, 5)" :key="k">{{ t }}</dd></template>
        <template v-if="item.ps.length === 1 && item.ps[0].servicos?.length"><dt>Serviços</dt><dd>{{ item.ps[0].servicos.join(", ") }}</dd></template>
        <dt>Aberto há</dt><dd>{{ dono ? duracao((Date.now() - dono.criado) / 1000) : "" }}</dd>
        <template v-if="det?.versao"><dt>Versão</dt><dd>{{ det.versao }}</dd></template>
        <template v-if="det?.exe"><dt>Arquivo</dt><dd class="escrita"><button class="ligacao" title="Abrir o local" @click="pulsoMostrar(det.exe).catch(dizer)">{{ det.exe }}</button></dd></template>
        <template v-if="det?.linha && det.linha.replaceAll('&quot;', '').trim() !== det.exe"><dt>Comando</dt><dd class="escrita comprido">{{ det.linha }}</dd></template>
      </dl>
      <label v-if="det?.prioridade" class="campo-lado">Prioridade<select :value="det.prioridade" @change="mudarPrioridade(($event.target as HTMLSelectElement).value)"><option v-for="[id, nome] in prioridades" :key="id" :value="id">{{ nome }}</option></select></label>
      <label v-if="det?.prioridade" class="campo-lado">Modo de eficiência<input type="checkbox" role="switch" :checked="det.eficiente" @change="eficiencia(($event.target as HTMLInputElement).checked)" /></label>
    </template>
    <template v-else>
      <header><Icone nome="monitor" :tamanho="28" /><div><h2>Este PC</h2><small v-if="pc">Ligado há {{ duracao(pc.ligadoMs / 1000) }}</small></div></header>
      <ul v-if="pecas && pc">
        <li style="--cor: var(--cor-cpu)"><small>Processador</small><b>{{ pc.cpuNome }}</b><small>{{ pecas.nucleos }} núcleos, {{ pecas.logicos }} threads{{ pc.cpuGraus !== null ? `, ${num(pc.cpuGraus)} °C` : "" }}</small></li>
        <li style="--cor: var(--cor-mem)"><small>Memória</small><b>{{ num(pc.memTotal / 2 ** 30) }} GB {{ pecas.memoria }}</b><small v-if="pecas.encaixes">{{ pecas.mts ? `${pecas.mts} MT/s, ` : "" }}{{ pecas.pentes.length }} de {{ pecas.encaixes }} encaixes usados</small></li>
        <li v-for="d in pecas.discos" :key="d.nome" style="--cor: var(--cor-disco)"><small>Disco {{ d.nome }}</small><b>{{ d.modelo || "Disco" }}</b><small>{{ bytes(d.total, 0) }}, {{ d.tipo }}</small></li>
        <li v-if="pecas.rede.nome" style="--cor: var(--cor-rede)"><small>Rede</small><b>{{ pecas.rede.nome }}</b><small>{{ velocidade(pecas.rede.vel) }}</small></li>
        <li v-if="pc.gpu" style="--cor: var(--cor-gpu)"><small>Placa de vídeo</small><b>{{ pc.gpu.nome }}</b><small v-if="pc.gpu.memTotal">{{ bytes(pc.gpu.memTotal) }} de memória</small></li>
      </ul>
    </template>
  </aside>
</template>

<style>
.lado-pulso { display: flex; flex-direction: column; gap: 12px; min-height: 0; padding: 14px; overflow: hidden auto; border-radius: var(--raio-campo); background: var(--campo); scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.lado-pulso header { display: flex; align-items: center; gap: 12px }
.lado-pulso header > div { flex: 1; min-width: 0 }
.lado-pulso header > svg { flex: none; opacity: 0.85 }
.lado-pulso header button { flex: none; align-self: flex-start; background: none; box-shadow: none }
.lado-pulso header button:hover { background: var(--botao-foco) }
.lado-pulso h2 { font: var(--peso-titulo) var(--letra-titulo)/20px var(--fonte-titulo); overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.lado-pulso small { font-size: var(--letra-2); color: var(--texto-2) }
.lado-pulso header small { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.lado-pulso .botoes { display: flex; gap: 8px }
.lado-pulso .botoes button { display: flex; flex: 1; align-items: center; justify-content: center; gap: 8px; width: auto; height: 32px; border-radius: calc(var(--raio-campo) - 2px) }
.lado-pulso .perigo:hover { background: #c42b1c; color: #fff }
.lado-pulso .nota { font-size: var(--letra-2); color: var(--texto-2) }
.lado-pulso dl { display: grid; gap: 2px }
.lado-pulso dt { margin-top: 8px; font-size: var(--letra-2); color: var(--texto-2) }
.lado-pulso dd { margin: 0; overflow-wrap: anywhere }
.lado-pulso .escrita { font-size: var(--letra-2); user-select: text }
.lado-pulso .comprido { max-height: 90px; overflow-y: auto; scrollbar-width: thin }
.lado-pulso .ligacao { display: inline; width: auto; height: auto; background: none; box-shadow: none; overflow-wrap: anywhere }
.lado-pulso .ligacao:hover { text-decoration: underline }
.campo-lado { display: flex; align-items: center; justify-content: space-between; gap: 10px }
.pulso select { height: 30px; padding: 0 8px; border: 0; outline: 0; font: inherit; color: var(--texto); border-radius: calc(var(--raio-campo) - 4px); background: var(--botao) }
.pulso select option { color: var(--texto); background: var(--menu-fundo) }
.lado-pulso ul { display: grid; gap: 14px; margin: 0; padding: 0; list-style: none }
.lado-pulso li { display: grid; gap: 1px; padding-left: 12px; border-left: 3px solid var(--cor) }
.lado-pulso li b { font-weight: 500 }
</style>
