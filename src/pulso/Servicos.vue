<script setup lang="ts">
// Os serviços do Windows. Ligar e parar pede a aprovação do Windows a cada vez.
import { computed, onBeforeUnmount, ref } from "vue";
import { simples } from "../acervo/pasta";
import Icone from "../Icone.vue";
import { pulsoServico, pulsoServicos, type Servico } from "../ponte";
import { busca, dizer, mostrarProcesso, pausado, perguntar } from "./estado";
import { abrirMenu, type LinhaDoMenu } from "./menu";
import Tabela, { type Coluna } from "./Tabela.vue";
const todos = ref<Servico[]>([]), ordem = ref("nome"), desce = ref(false), qual = ref(""), filtro = ref("tudo"), mexendo = ref(false);
const filtros = [{ id: "tudo", nome: "Todos" }, { id: "rodando", nome: "Rodando" }, { id: "parado", nome: "Parados" }];
const inicios: Record<string, string> = { automatico: "Automático", atraso: "Automático, com atraso", manual: "Manual", desligado: "Desligado" };
const ler = async () => { if (!pausado.value && document.visibilityState === "visible") todos.value = await pulsoServicos().catch(() => todos.value); };
void ler();
const bate = window.setInterval(ler, 3000);
onBeforeUnmount(() => clearInterval(bate));
const colunas: Coluna[] = [{ id: "nome", nome: "Serviço", largura: "minmax(190px, 1.2fr)" }, { id: "estado", nome: "Situação", largura: "104px" }, { id: "inicio", nome: "Começa", largura: "150px" }, { id: "pid", nome: "PID", largura: "66px", num: true }, { id: "sobre", nome: "Para que serve", largura: "minmax(160px, 2fr)" }];
const linhas = computed(() => {
  const t = simples(busca.value.trim()), s = desce.value ? -1 : 1, c = (x: Servico) => { const k = x[ordem.value as keyof Servico]; return typeof k === "string" ? k.toLowerCase() : Number(k); };
  return todos.value.filter((x) => (filtro.value === "tudo" || x.estado === filtro.value) && (!t || String(x.pid) === t || simples(`${x.nome} ${x.id} ${x.sobre}`).includes(t))).sort((a, b) => { const x = c(a), y = c(b); return x < y ? -s : x > y ? s : a.id < b.id ? -1 : 1; });
});
const atual = computed(() => todos.value.find((s) => s.id === qual.value));
async function mexer(s: Servico, acao: "iniciar" | "parar" | "reiniciar") {
  const verbo = { iniciar: "Ligar", parar: "Parar", reiniciar: "Reiniciar" }[acao];
  if (acao !== "iniciar" && !(await perguntar({ titulo: `${verbo} ${s.nome}?`, texto: "O que depende dele para de funcionar até ele voltar. O Windows vai pedir a sua aprovação.", botao: verbo, cadeado: true }))) return;
  mexendo.value = true;
  await pulsoServico(s.id, acao).then(() => dizer(`${s.nome}: ${{ iniciar: "ligado", parar: "parado", reiniciar: "reiniciado" }[acao]}.`), dizer);
  mexendo.value = false; void ler();
}
const menuDe = (e: MouseEvent, s: Servico) => abrirMenu(e, [...(s.estado === "parado" ? [{ nome: "Ligar", icone: "tocar", fazer: () => mexer(s, "iniciar") }] : [{ nome: "Parar", icone: "parar", fazer: () => mexer(s, "parar") }, { nome: "Reiniciar", icone: "reiniciar", fazer: () => mexer(s, "reiniciar") }]) as LinhaDoMenu[], ...(s.pid ? [{ nome: "Ver o processo", icone: "painel", separa: true, fazer: () => mostrarProcesso(s.pid) }] as LinhaDoMenu[] : []), { nome: "Copiar o nome", icone: "copiar", fazer: () => navigator.clipboard.writeText(s.id).then(() => dizer("Nome copiado."), dizer) }]);
</script>

<template>
  <div class="faixa-pulso">
    <div class="opcoes-pulso" role="radiogroup" aria-label="Quais mostrar"><button v-for="f in filtros" :key="f.id" role="radio" :aria-checked="filtro === f.id" @click="filtro = f.id">{{ f.nome }}</button></div>
    <span class="fraco">{{ todos.filter((s) => s.estado === "rodando").length }} de {{ todos.length }} rodando</span><span class="estica" />
    <button class="com-nome" :disabled="!atual || atual.estado !== 'parado' || atual.inicio === 'desligado' || mexendo" @click="mexer(atual!, 'iniciar')"><Icone nome="tocar" :tamanho="13" />Ligar</button><button class="com-nome" :disabled="!atual?.para || mexendo" @click="mexer(atual!, 'parar')"><Icone nome="parar" :tamanho="13" />Parar</button><button class="com-nome" :disabled="!atual?.para || mexendo" @click="mexer(atual!, 'reiniciar')"><Icone nome="reiniciar" :tamanho="13" />Reiniciar</button>
  </div>
  <Tabela nome="Serviços" :linhas="linhas" :colunas="colunas" :ordem="ordem" :desce="desce" :escolhida="qual" vazia="Nenhum serviço assim." @ordenar="(c) => { desce = ordem === c ? !desce : false; ordem = c; }" @escolher="(s) => (qual = s.id)" @abrir="(s) => s.pid && mostrarProcesso(s.pid)" @menu="menuDe">
    <template #default="{ l }"><span :title="l.id">{{ l.nome }}</span><span class="situacao" :class="l.estado"><i />{{ { rodando: "Rodando", parado: "Parado", mudando: "Mudando" }[l.estado] }}</span><span class="fraco">{{ inicios[l.inicio] ?? "" }}</span><span class="num fraco">{{ l.pid || "" }}</span><span class="fraco" :title="l.sobre">{{ l.sobre }}</span></template>
  </Tabela>
</template>

<style>
.situacao { display: flex; align-items: center; gap: 8px }
.situacao i { flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--apagado) }
.situacao.rodando i { background: var(--cor-rede) }
.situacao.parado { color: var(--texto-2) }
</style>
