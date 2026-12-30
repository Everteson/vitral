<script setup lang="ts">
// Quem está em cada porta, e com quem cada programa fala.
import { computed, onBeforeUnmount, ref } from "vue";
import { simples } from "../acervo/pasta";
import IconeApp from "../IconeApp.vue";
import Icone from "../Icone.vue";
import { pulsoPortas, type PortaAberta } from "../ponte";
import { busca, dizer, encerrar, icone, leitura, mostrarProcesso, pausado } from "./estado";
import { abrirMenu } from "./menu";
import Tabela, { type Coluna } from "./Tabela.vue";
type Item = PortaAberta & { id: string; nome: string; exe: string; criado: number };
const portas = ref<PortaAberta[]>([]), ordem = ref("porta"), desce = ref(false), qual = ref(""), filtro = ref("esperando");
const filtros = [{ id: "esperando", nome: "Esperando ligação" }, { id: "ligada", nome: "Ligadas" }, { id: "tudo", nome: "Tudo" }];
const ler = async () => { if (!pausado.value && document.visibilityState === "visible") portas.value = await pulsoPortas().catch(() => portas.value); };
void ler();
const bate = window.setInterval(ler, 2000);
onBeforeUnmount(() => clearInterval(bate));
if (busca.value) filtro.value = "tudo";
const colunas: Coluna[] = [{ id: "nome", nome: "Programa", largura: "minmax(170px, 1.4fr)" }, { id: "pid", nome: "PID", largura: "66px", num: true }, { id: "tipo", nome: "Tipo", largura: "60px" }, { id: "porta", nome: "Porta", largura: "72px", num: true }, { id: "local", nome: "Neste PC", largura: "minmax(110px, 1fr)" }, { id: "remoto", nome: "Falando com", largura: "minmax(150px, 1.3fr)" }, { id: "estado", nome: "Situação", largura: "104px" }];
const linhas = computed<Item[]>(() => {
  const l = leitura.value!, donos = new Map(l.processos.map((p) => [p.pid, p])), t = simples(busca.value.trim()), repete = new Map<string, number>();
  const v = portas.value.filter((p) => filtro.value === "tudo" || p.estado === filtro.value).map((p) => {
    const d = donos.get(p.pid), base = `${p.tipo}${p.local}:${p.porta}>${p.remoto}#${p.pid}`, n = repete.get(base) ?? 0; repete.set(base, n + 1);
    return { ...p, id: `${base}/${n}`, nome: d ? (d.servicos?.length ? `Serviço: ${d.servicos.join(", ")}` : d.nome) : p.pid ? "Já fechou" : "Windows", exe: d ? l.grupos[d.grupo].exe : "", criado: d?.criado ?? 0 };
  }).filter((p) => !t || String(p.porta) === t || String(p.pid) === t || simples(`${p.nome} ${p.local} ${p.remoto}`).includes(t));
  const c = (x: Item) => { const k = x[ordem.value as keyof Item]; return typeof k === "string" ? k.toLowerCase() : k; }, s = desce.value ? -1 : 1;
  return v.sort((a, b) => { const x = c(a), y = c(b); return x < y ? -s : x > y ? s : a.id < b.id ? -1 : 1; });
});
const menuDe = (e: MouseEvent, p: Item) => abrirMenu(e, [{ nome: "Ver o processo", icone: "painel", fazer: () => mostrarProcesso(p.pid) }, { nome: "Copiar o endereço", icone: "copiar", fazer: () => navigator.clipboard.writeText(p.remoto || `${p.local.includes(":") ? `[${p.local}]` : p.local}:${p.porta}`).then(() => dizer("Endereço copiado."), dizer) }, ...(p.criado ? [{ nome: `Encerrar ${p.nome.length > 20 ? "o processo" : p.nome}`, icone: "fechar" as const, separa: true, fazer: () => encerrar(p.nome, [p]) }] : [])]);
</script>

<template>
  <div class="faixa-pulso"><div class="opcoes-pulso" role="radiogroup" aria-label="Quais mostrar"><button v-for="f in filtros" :key="f.id" role="radio" :aria-checked="filtro === f.id" @click="filtro = f.id">{{ f.nome }}</button></div><span class="fraco">{{ linhas.length }} na lista. Dois cliques vão para o processo.</span></div>
  <Tabela nome="Conexões" :linhas="linhas" :colunas="colunas" :ordem="ordem" :desce="desce" :escolhida="qual" vazia="Nenhuma conexão assim." @ordenar="(c) => { desce = ordem === c ? !desce : false; ordem = c; }" @escolher="(p) => (qual = p.id)" @abrir="(p) => mostrarProcesso(p.pid)" @menu="menuDe">
    <template #default="{ l }"><span class="com-icone"><IconeApp v-if="l.exe" :id="icone(l.exe)" :tamanho="18" /><Icone v-else nome="engrenagem" :tamanho="18" /><span>{{ l.nome }}</span></span><span class="num fraco">{{ l.pid }}</span><span class="fraco">{{ l.tipo }}</span><span class="num">{{ l.porta }}</span><span :class="{ fraco: l.local === '0.0.0.0' || l.local === '::' }">{{ l.local === "0.0.0.0" || l.local === "::" ? "Qualquer endereço" : l.local }}</span><span>{{ l.remoto }}</span><span class="fraco">{{ { esperando: "Esperando", ligada: "Ligada", ligando: "Ligando", fechando: "Fechando" }[l.estado] ?? "Fechada" }}</span></template>
  </Tabela>
</template>
