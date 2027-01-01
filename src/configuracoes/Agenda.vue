<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { corDe, cores, nomesDasCores } from "../agenda/itens";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import { agendasLer, agendasMudar, agendasOlhar, agendasPor, agendasSite, agendasTirar, ouvir, type AgendaDeFora } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";

const FERIADOS = "https://calendar.google.com/calendar/ical/pt.brazilian%23holiday%40group.v.calendar.google.com/public/basic.ics";
const lista = ref<AgendaDeFora[]>([]), endereco = ref(""), erro = ref(""), ligando = ref(false), certeza = ref(0);
void agendasLer().then((v) => (lista.value = v));
ouvir("agendas", (v) => (lista.value = v));

/** O endereço sai da tela assim que entra: vale como senha. */
async function por(qual: string) {
  if (ligando.value || !qual.trim()) return;
  ligando.value = true; erro.value = "";
  try { await agendasPor(qual); endereco.value = ""; if (!config.value.agendas.ligado) await mudar({ agendas: { ligado: true } }); } catch (e) { erro.value = String(e); }
  ligando.value = false;
}
const tentar = (p: Promise<unknown>) => void p.catch((e) => (erro.value = String(e)));
let esquece = 0;
function tirar(id: number) {
  clearTimeout(esquece);
  if (certeza.value === id) { certeza.value = 0; tentar(agendasTirar(id)); return; }
  certeza.value = id; esquece = window.setTimeout(() => (certeza.value = 0), 4000);
}
onBeforeUnmount(() => clearTimeout(esquece));
function situacao(a: AgendaDeFora) {
  if (!a.ligada) return "Desligada";
  const d = new Date(a.quando), hora = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }), visto = d.toDateString() === new Date().toDateString() ? `às ${hora}` : `em ${d.toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" })}, ${hora}`;
  return a.erro ? `${a.erro} O que aparece é de ${visto.replace(/^às |^em /, "")}.` : `${a.quantos === 1 ? "1 evento" : `${a.quantos} eventos`} pela frente, visto ${visto}`;
}
</script>

<template>
  <h2>Agenda</h2>
  <Linha chave nome="Mostrar os eventos das agendas" sobre="Nas notas, no calendário, no dashboard e nos widgets. Só para ver: criar e mudar é na própria agenda." :ligada="config.agendas.ligado" @trocar="(ligado) => mudar({ agendas: { ligado } })" />
  <div v-for="a in lista" :key="a.id" class="linha-opcao agenda-de-fora">
    <button class="cor-da-agenda" :style="{ '--cor': corDe(a.cor) }" :aria-label="`Cor de ${a.nome}: ${nomesDasCores[a.cor]}. Trocar`" title="Trocar a cor" @click="tentar(agendasMudar(a.id, { cor: (a.cor + 1) % cores.length }))"><i /></button>
    <span><input :value="a.nome" type="text" maxlength="40" spellcheck="false" aria-label="Nome da agenda" @change="tentar(agendasMudar(a.id, { nome: ($event.target as HTMLInputElement).value }))" /><small>{{ situacao(a) }}</small></span>
    <input type="checkbox" role="switch" :checked="a.ligada" :aria-label="`Mostrar ${a.nome}`" @change="tentar(agendasMudar(a.id, { ligada: ($event.target as HTMLInputElement).checked }))" />
    <button v-if="certeza === a.id" class="com-texto" @click="tirar(a.id)">Tirar?</button>
    <button v-else :aria-label="`Tirar ${a.nome}`" title="Tirar" @click="tirar(a.id)"><Icone nome="fechar" :tamanho="12" /></button>
  </div>

  <h3>{{ lista.length ? "Pôr outra" : "Ligar o Google Agenda" }}</h3>
  <div class="ligar-agenda">
    <ol>
      <li>Abra as configurações do Google Agenda e escolha a sua agenda na lista da esquerda.</li>
      <li>Em "Integrar agenda", copie o <b>Endereço secreto no formato iCal</b>.</li>
      <li>Cole aqui embaixo.</li>
    </ol>
    <form @submit.prevent="por(endereco)">
      <input v-model="endereco" class="segredo" type="text" autocomplete="off" spellcheck="false" placeholder="Endereço secreto" aria-label="Endereço secreto da agenda" @input="erro = ''" />
      <button class="com-texto" :disabled="ligando || !endereco.trim()">{{ ligando ? "Lendo" : "Ligar" }}</button>
    </form>
    <p v-if="erro" role="alert">{{ erro }}</p>
    <footer>
      <button type="button" class="com-texto" @click="tentar(agendasSite())">Abrir o Google Agenda</button>
      <button v-if="!lista.some((a) => a.nome === 'Feriados no Brasil')" type="button" class="com-texto" :disabled="ligando" @click="por(FERIADOS)">Pôr os feriados do Brasil</button>
    </footer>
  </div>
  <p class="fontes">Quem tem esse endereço vê a sua agenda. Ele fica cifrado neste PC e não aparece de novo. Se ele vazar, o Google troca por outro na mesma página. Agendas do Outlook e da Apple também servem, pelo endereço iCal delas.</p>

  <template v-if="lista.length && config.agendas.ligado">
    <h3>Atualizar</h3>
    <Escolha nome="De quanto em quanto tempo" sobre="Abrir as notas, a agenda ou o dashboard também atualiza." :valor="String(config.agendas.minutos)" :opcoes="[{ id: '5', nome: '5 min' }, { id: '15', nome: '15 min' }, { id: '30', nome: '30 min' }, { id: '60', nome: '1 hora' }]" @trocar="(m) => mudar({ agendas: { minutos: +m } })" />
    <Linha nome="Atualizar agora"><button class="com-texto" @click="agendasOlhar(true)">Atualizar</button></Linha>
  </template>
</template>

<style>
.linha-opcao.agenda-de-fora { justify-content: flex-start; gap: 10px }
.agenda-de-fora > span { flex: 1; min-width: 0 }
.agenda-de-fora > span input { width: 100%; height: 22px; margin-left: -6px; padding: 0 6px; border: 0; outline: 0; font: inherit; font-weight: 500; color: var(--texto); background: none; border-radius: 4px; text-overflow: ellipsis }
.agenda-de-fora > span input:is(:hover, :focus) { background: var(--campo) }
.agenda-de-fora > button { flex: none }
.cor-da-agenda i { width: 12px; height: 12px; border-radius: 50%; background: var(--cor) }
.ligar-agenda { padding: 12px 14px; border-radius: var(--raio-campo); background: var(--campo) }
.ligar-agenda ol { padding-left: 18px; line-height: 1.6 }
.ligar-agenda form { display: flex; gap: 6px; margin-top: 10px }
.ligar-agenda form input { flex: 1; min-width: 0; height: 34px; padding: 0 10px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: calc(var(--raio-campo) - 2px); user-select: text }
.ligar-agenda form input::placeholder { color: var(--texto-2) }
.ligar-agenda .segredo:not(:placeholder-shown) { -webkit-text-security: disc }
.ligar-agenda .com-texto { flex: none; width: auto; height: 34px; padding: 0 16px; border-radius: calc(var(--raio-campo) - 2px) }
.ligar-agenda p { margin-top: 8px }
.ligar-agenda footer { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px }
</style>
