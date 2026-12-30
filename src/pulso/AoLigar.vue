<script setup lang="ts">
// O que abre junto com o Windows. Desligar não apaga nada.
import { computed, ref } from "vue";
import { simples } from "../acervo/pasta";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { pulsoAoLigar, pulsoAoLigarMudar, pulsoMostrar, type ItemAoLigar } from "../ponte";
import { busca, dizer, icone } from "./estado";
import { abrirMenu } from "./menu";
import Tabela, { type Coluna } from "./Tabela.vue";
const todos = ref<ItemAoLigar[]>([]), ordem = ref("nome"), desce = ref(false), qual = ref(""), pronto = ref(false);
const ler = () => pulsoAoLigar().then((v) => { todos.value = v; pronto.value = true; }, dizer);
void ler();
const colunas: Coluna[] = [{ id: "nome", nome: "Programa", largura: "minmax(180px, 1fr)" }, { id: "ligado", nome: "Abre junto", largura: "96px" }, { id: "origem", nome: "Como abre", largura: "150px" }, { id: "doPc", nome: "Vale para", largura: "130px" }, { id: "comando", nome: "Comando", largura: "minmax(200px, 2fr)" }];
const origens = { registro: "Registro", pasta: "Pasta Inicializar", tarefa: "Tarefa agendada", loja: "App da loja" };
const linhas = computed(() => { const t = simples(busca.value.trim()), s = desce.value ? -1 : 1, c = (x: ItemAoLigar) => { const k = x[ordem.value as keyof ItemAoLigar]; return typeof k === "string" ? k.toLowerCase() : Number(k); }; return todos.value.filter((x) => !t || simples(`${x.nome} ${x.comando}`).includes(t)).sort((a, b) => { const x = c(a), y = c(b); return x < y ? -s : x > y ? s : a.id < b.id ? -1 : 1; }); });
const copiar = (t: string) => navigator.clipboard.writeText(t).then(() => dizer("Comando copiado."), dizer);
async function trocar(i: ItemAoLigar, e?: Event) {
  const sim = !i.ligado;
  await pulsoAoLigarMudar(i.id, sim).then(() => dizer(sim ? `${i.nome} volta a abrir com o Windows.` : `${i.nome} não abre mais com o Windows. Nada foi apagado.`), (x) => { if (e) (e.target as HTMLInputElement).checked = i.ligado; dizer(x); });
  await ler();
}
</script>

<template>
  <div class="faixa-pulso"><span class="fraco">{{ todos.filter((i) => i.ligado).length }} de {{ todos.length }} abrem junto com o Windows. O cadeado pede a aprovação do Windows para mudar.</span></div>
  <Tabela nome="Ao ligar o PC" :linhas="linhas" :colunas="colunas" :ordem="ordem" :desce="desce" :escolhida="qual" :vazia="pronto ? 'Nada abre junto com o Windows.' : 'Lendo…'" @ordenar="(c) => { desce = ordem === c ? !desce : false; ordem = c; }" @escolher="(i) => (qual = i.id)" @menu="(e, i) => abrirMenu(e, [{ nome: i.ligado ? 'Não abrir mais junto' : 'Abrir junto com o Windows', icone: 'sair', fazer: () => trocar(i) }, ...(i.exe ? [{ nome: 'Abrir o local do arquivo', icone: 'pasta' as const, separa: true, fazer: () => pulsoMostrar(i.exe).catch(dizer) }] : []), { nome: 'Copiar o comando', icone: 'copiar', fazer: () => copiar(i.comando) }])">
    <template #default="{ l }"><span class="com-icone" :class="{ fraco: !l.ligado }"><IconeApp :id="l.app || icone(l.exe)" :tamanho="18" /><span>{{ l.nome }}</span><em v-if="l.sumiu" class="sumiu">Não existe mais</em></span><span class="chave-tabela"><input type="checkbox" role="switch" :checked="l.ligado" :aria-label="`Abrir ${l.nome} junto com o Windows`" @click.stop @change="trocar(l, $event)" /></span><span class="fraco">{{ origens[l.origem] }}</span><span class="com-icone fraco"><Icone v-if="l.admin" nome="cadeado" :tamanho="12" />{{ l.doPc ? "Todas as contas" : "Só você" }}</span><span class="fraco" :title="l.comando">{{ l.comando }}</span></template>
  </Tabela>
</template>

<style>
.tabela-pulso .chave-tabela { display: flex; align-items: center }
.sumiu { flex: none; padding: 0 7px; font-style: normal; font-size: var(--letra-2); line-height: 18px; border-radius: 9px; background: color-mix(in srgb, var(--alerta) 26%, transparent) }
</style>
