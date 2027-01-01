<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import Icone from "../Icone.vue";
import { apagar, chave, corDe, criar, deChave, dica, doDia as itensDoDia, eventos, lerHora, maiuscula, marcas, notas } from "./notas";

/** Com a barra de cima, quem escreve é o painel de notas; aqui só se vê as do dia. */
defineProps<{ escrever: boolean }>();

const hoje = ref(chave(new Date()));
// Vira o dia mesmo com a agenda aberta.
const bate = window.setInterval(() => (hoje.value = chave(new Date())), 30000);
onBeforeUnmount(() => clearInterval(bate));

const escolhido = ref(hoje.value);
const mes = ref(deChave(hoje.value.slice(0, 8) + "01"));
const titulo = computed(() => maiuscula(mes.value.toLocaleDateString("pt-BR", { month: "long", year: "numeric" }).replace(" de ", " ")));
const semana = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const dias = computed(() => {
  const a = mes.value.getFullYear(), m = mes.value.getMonth(), antes = new Date(a, m, 1).getDay();
  return Array.from({ length: 42 }, (_, i) => { const d = new Date(a, m, i - antes + 1); return { id: chave(d), n: d.getDate(), fora: d.getMonth() !== m }; });
});
const bolinhas = computed(() => marcas(notas.value, eventos.value, dias.value[0].id, dias.value[41].id));
const doDia = computed(() => itensDoDia(notas.value, eventos.value, escolhido.value));
const nomeDia = computed(() => deChave(escolhido.value).toLocaleDateString("pt-BR", { day: "numeric", month: "long" }));

const texto = ref(""), hora = ref(""), erro = ref("");
function andar(n: number) { mes.value = new Date(mes.value.getFullYear(), mes.value.getMonth() + n, 1); }
function voltarHoje() { escolhido.value = hoje.value; mes.value = deChave(hoje.value.slice(0, 8) + "01"); }
function escolher(d: { id: string; fora: boolean }) { escolhido.value = d.id; if (d.fora) mes.value = deChave(d.id.slice(0, 8) + "01"); }

async function salvar() {
  const h = lerHora(hora.value), t = texto.value.trim();
  erro.value = h === null ? "Hora inválida. Exemplo: 14:30." : "";
  if (!t || h === null) return;
  try { await criar(escolhido.value, h, t); texto.value = hora.value = ""; } catch (e) { erro.value = `Não salvou: ${e}`; }
}
</script>

<template>
  <article class="calendario placa" data-cartao>
    <header>
      <h1><button class="hoje" title="Voltar para hoje" @click="voltarHoje">{{ titulo }}</button></h1>
      <button aria-label="Mês anterior" @click="andar(-1)"><Icone nome="esquerda" /></button>
      <button aria-label="Próximo mês" @click="andar(1)"><Icone nome="direita" /></button>
    </header>
    <div class="grade">
      <small v-for="s in semana" :key="s">{{ s }}</small>
      <button v-for="d in dias" :key="d.id" :class="{ fora: d.fora, atual: d.id === hoje, escolhido: d.id === escolhido }" :aria-pressed="d.id === escolhido" @click="escolher(d)">{{ d.n }}<span v-if="bolinhas.has(d.id)" class="marcas"><i v-for="c in bolinhas.get(d.id)" :key="c" :style="{ background: c }" /></span></button>
    </div>
    <ul v-if="doDia.length">
      <li v-for="n in doDia" :key="n.chave"><i v-if="n.evento" class="da-agenda" :style="{ background: corDe(n.evento.cor) }" /><time>{{ n.hora || "Dia todo" }}</time><span :title="dica(n)">{{ n.texto }}</span><button v-if="n.nota !== undefined" :aria-label="`Apagar ${n.texto}`" @click="apagar(n.nota)"><Icone nome="fechar" :tamanho="12" /></button></li>
    </ul>
    <form v-if="escrever" @submit.prevent="salvar">
      <input v-model="hora" class="hora" type="text" maxlength="5" placeholder="Hora" aria-label="Hora" />
      <input v-model="texto" type="text" maxlength="200" :placeholder="`Nota para ${nomeDia}`" aria-label="Nota" />
      <button aria-label="Salvar nota"><Icone nome="mais" /></button>
    </form>
    <p v-if="erro" class="erro">{{ erro }}</p>
  </article>
</template>

<style>
.calendario { padding: 12px }
.calendario header { display: flex; align-items: center; gap: 6px; margin-bottom: 6px }
.calendario h1 { flex: 1; font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.calendario .hoje { width: auto; padding: 0 6px; background: none; border-radius: var(--raio-campo) }
.calendario .hoje:hover { background: var(--campo) }
.grade { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px }
.grade small { padding: 4px 0; text-align: center; font-size: var(--letra-2); color: var(--texto-2) }
.grade button { position: relative; width: 100%; height: 34px; border-radius: var(--raio-dia); background: none; font-variant-numeric: tabular-nums }
.grade button:hover { background: var(--botao) }
.grade .fora { color: var(--apagado-texto) }
.grade .escolhido { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.grade .atual { background: var(--ligado); color: var(--no-ligado); text-shadow: none; font-weight: 600 }
.grade .atual:hover { background: var(--ligado) }
.grade .marcas { bottom: 4px }
.calendario ul { max-height: 108px; margin: 8px 0 0; padding: 0; overflow-y: auto; list-style: none; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.calendario li { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 4px 0 10px; background: var(--campo); border-radius: var(--raio-campo) }
.calendario li + li { margin-top: 3px }
.calendario li time { flex: none; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
.calendario li span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.calendario li button { background: none; box-shadow: none }
.calendario li button:hover { background: var(--botao-foco) }
.calendario form { display: flex; gap: 4px; margin-top: 8px }
.calendario input { flex: 1; min-width: 0; height: 34px; padding: 0 10px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: var(--raio-campo); user-select: text }
.calendario input.hora { flex: none; width: 58px }
.calendario input::placeholder { color: var(--texto-2) }
.calendario input:focus { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.calendario form button { flex: none; width: 34px; height: 34px; border-radius: var(--raio-campo) }
.calendario .erro { margin-top: 6px; font-size: var(--letra-2) }
</style>
