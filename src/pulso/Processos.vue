<script setup lang="ts">
// Quem está aberto: por app, em árvore ou um por um.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { simples } from "../acervo/pasta";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import type { Um } from "../ponte";
import { busca, bytes, discoTotal, encerrar, escolhido, icone, leitura, num, passado, pct, porSegundo } from "./estado";
import Grafico from "./Grafico.vue";
import Lado from "./Lado.vue";
import { abrirMenu, menuDe } from "./menu";
import Tabela, { type Coluna } from "./Tabela.vue";

export interface Item { id: string; nivel: number; nome: string; sub: string; exe: string; ps: Um[]; /** Todos dele, para as contas e para encerrar. */ abre: boolean; aberto: boolean; cpu: number; mem: number; es: number; disco: number; rede: number; gpu: number; alcas: number; threads: number; pid: number; tipo: string; travado?: number; parado: boolean }
const vista = ref<"apps" | "arvore" | "lista">("apps"), filtro = ref<"tudo" | "app" | "fundo" | "windows">("tudo"), ordem = ref("cpu"), desce = ref(true), abertos = ref(new Set<string>()), fechados = ref(new Set<string>());
const vistas = [{ id: "apps", nome: "Por app", icone: "painel" }, { id: "arvore", nome: "Em árvore", icone: "encaixe" }, { id: "lista", nome: "Um por um", icone: "lista" }] as const;
const filtros = [{ id: "tudo", nome: "Tudo" }, { id: "app", nome: "Apps" }, { id: "fundo", nome: "Segundo plano" }, { id: "windows", nome: "Windows" }] as const;

const nomeDe = (p: Um) => (p.servicos?.length ? `Serviço: ${p.servicos.join(", ")}` : p.nome);
const acha = (p: Um, t: string) => simples(`${p.nome} ${p.arquivo} ${p.janelas?.join(" ") ?? ""} ${p.servicos?.join(" ") ?? ""}`).includes(t) || String(p.pid) === t;
function item(id: string, nivel: number, ps: Um[], um: Um, extra: Partial<Item>): Item {
  const g = leitura.value!.grupos[um.grupo], trafego = leitura.value!.trafego, s = { cpu: 0, mem: 0, es: 0, disco: 0, rede: 0, gpu: 0, alcas: 0, threads: 0 };
  for (const p of ps) { s.cpu += p.cpu; s.mem += p.mem; s.es += p.es; s.gpu += p.gpu; s.alcas += p.alcas; s.threads += p.threads; const x = trafego?.[p.pid]; if (x) { s.disco += x[0] + x[1]; s.rede += x[2] + x[3]; } }
  const travado = ps.reduce<number | undefined>((a, p) => (p.travado === undefined ? a : Math.max(a ?? 0, p.travado)), undefined);
  return { id, nivel, nome: nomeDe(um), sub: um.arquivo, exe: g.exe, ps, abre: false, aberto: false, pid: um.pid, tipo: g.tipo, travado, parado: ps.every((p) => p.suspenso), ...s, gpu: Math.min(100, s.gpu), ...extra };
}
const chaves: Record<string, (i: Item) => number | string> = { nome: (i) => i.nome.toLowerCase(), pid: (i) => i.pid, cpu: (i) => i.cpu, mem: (i) => i.mem, es: (i) => i.es, disco: (i) => i.disco, rede: (i) => i.rede, gpu: (i) => i.gpu, alcas: (i) => i.alcas, threads: (i) => i.threads };
// Com o mouse em cima, os números andam mas as linhas ficam onde estão: ninguém clica no errado.
const parada = ref(false), lugares = new Map<string, number>();
let solta = 0;
function mexeu() { parada.value = true; clearTimeout(solta); solta = window.setTimeout(() => (parada.value = false), 2500); }
function ordenar(v: Item[]) {
  const c = chaves[ordem.value], s = desce.value ? -1 : 1;
  v.sort((a, b) => { if (parada.value) { const x = lugares.get(a.id), y = lugares.get(b.id); if (x !== undefined || y !== undefined) return (x ?? 1e9) - (y ?? 1e9); } const x = c(a), y = c(b); return x < y ? -s : x > y ? s : a.id < b.id ? -1 : 1; });
  return v;
}
const itens = shallowRef<Item[]>([]);
function montar() {
  const l = leitura.value;
  if (!l) return;
  const t = simples(busca.value.trim()), todos = l.processos, sai: Item[] = [], serve = (p: Um) => (filtro.value === "tudo" || l.grupos[p.grupo].tipo === filtro.value) && (!t || acha(p, t));
  const um = (p: Um, nivel: number, extra: Partial<Item> = {}) => item(`p${p.pid}:${p.criado}`, nivel, [p], p, { exe: exeDe(p), ...extra });
  const exeDe = (p: Um) => p.exe ?? l.grupos[p.grupo].exe;
  // Buscou um número: é aquele processo, e nunca o app inteiro dele.
  const exato = /^\d+$/.test(t) ? todos.find((p) => String(p.pid) === t) : undefined;
  if (exato) sai.push(um(exato, 0));
  else if (vista.value === "lista") sai.push(...ordenar(todos.filter(serve).map((p) => um(p, 0))));
  else if (vista.value === "apps") {
    const deles: Um[][] = l.grupos.map(() => []);
    for (const p of todos) deles[p.grupo].push(p);
    const grupos = l.grupos.map((g, i) => ({ g, ps: deles[i], dele: !t || simples(`${g.nome} ${g.chave}`).includes(t), achou: deles[i].some((p) => acha(p, t)) })).filter((x) => x.ps.length && (x.dele || x.achou) && (filtro.value === "tudo" || x.g.tipo === filtro.value));
    // Achou só alguns de dentro: o app vem aberto, mostrando só eles.
    const so = new Set(grupos.filter((x) => !x.dele).map((x) => `g${x.g.chave}`));
    const topo = ordenar(grupos.map(({ g, ps }) => (ps.length === 1 ? um(ps[0], 0, { exe: g.exe }) : item(`g${g.chave}`, 0, ps, ps[0], { nome: g.nome, sub: g.chave, abre: true, aberto: abertos.value.has(`g${g.chave}`) || so.has(`g${g.chave}`), pid: 0 }))));
    for (const i of topo) { sai.push(i); if (i.aberto) sai.push(...ordenar(i.ps.filter((p) => !so.has(i.id) || acha(p, t)).map((p) => um(p, 1)))); }
  } else {
    const onde = new Map(todos.map((p) => [p.pid, p])), filhos = new Map<Um, Um[]>(), raizes: Um[] = [];
    for (const p of todos) { const d = onde.get(p.pai); if (d && d !== p && d.criado <= p.criado) filhos.set(d, [...(filhos.get(d) ?? []), p]); else raizes.push(p); }
    const junta = (p: Um): Um[] => [p, ...(filhos.get(p) ?? []).flatMap(junta)];
    const por = (ps: Um[], nivel: number) => { for (const i of ordenar(ps.map((p) => { const f = junta(p); return um(p, nivel, { abre: f.length > 1, aberto: !fechados.value.has(`p${p.pid}:${p.criado}`), ps: [p], ...(f.some(serve) ? {} : { nivel: -1 }) }); }))) { if (i.nivel < 0) continue; sai.push(i); if (i.aberto) por(filhos.get(i.ps[0]) ?? [], nivel + 1); } };
    por(raizes, 0);
  }
  itens.value = sai;
  if (!parada.value) { lugares.clear(); sai.forEach((i, n) => lugares.set(i.id, n)); }
}
watch([leitura, busca, vista, filtro, abertos, fechados], montar, { immediate: true });
watch([ordem, desce], () => { parada.value = false; montar(); });
const porColuna = (c: string) => { if (ordem.value === c) desce.value = !desce.value; else { ordem.value = c; desce.value = c !== "nome" && c !== "pid"; } };
function abrirOuFechar(i: Item | undefined, sim?: boolean) {
  if (!i?.abre || i.aberto === sim) return;
  const qual = vista.value === "arvore" ? fechados : abertos, n = new Set(qual.value);
  if (!n.delete(i.id)) n.add(i.id);
  qual.value = n;
}
const atual = computed(() => itens.value.find((i) => i.id === escolhido.value));
const fim = (i: Item) => encerrar(i.nome, i.ps, 0, i.tipo === "windows" ? "Ele é do Windows, e algo do sistema pode parar até reiniciar." : "");
function tecla(e: KeyboardEvent, i: Item | undefined) {
  if (e.key === "ArrowRight") abrirOuFechar(i, true); else if (e.key === "ArrowLeft") abrirOuFechar(i, false); else if (e.key === "Enter") abrirOuFechar(i); else if (e.key === "Delete" && i) void fim(i); else return;
  e.preventDefault();
}
const pc = computed(() => leitura.value!.pc), alto = (f: (m: typeof pc.value) => number, piso: number) => Math.max(piso, ...passado.value.map(f)) * 1.1;
/** Com o modo administrador, disco e rede de cada um. Sem ele, só o que o programa lê e grava, que mistura os dois. */
const comAdmin = computed(() => !!leitura.value!.trafego);
const colunas = computed<Coluna[]>(() => {
  const m = pc.value, tudo: Coluna[] = [
    { id: "nome", nome: "Nome", largura: "minmax(180px, 1fr)", total: `${itens.value.length} ${itens.value.length === 1 ? "linha" : vista.value === "apps" ? "programas" : "processos"}` }, { id: "pid", nome: "PID", largura: "66px", num: true }, { id: "cpu", nome: "CPU", largura: "74px", num: true, total: pct(m.cpu) }, { id: "mem", nome: "Memória", largura: "88px", num: true, total: `${num((m.mem / m.memTotal) * 100)}%` },
    ...(comAdmin.value ? [{ id: "disco", nome: "Disco", largura: "92px", num: true, total: porSegundo(discoTotal(m)) }, { id: "rede", nome: "Rede", largura: "92px", num: true, total: porSegundo(m.desce + m.sobe) }] : [{ id: "es", nome: "E/S", largura: "92px", num: true, total: porSegundo(leitura.value!.processos.reduce((a, p) => a + p.es, 0)) }]), { id: "gpu", nome: "GPU", largura: "70px", num: true, total: m.gpu ? pct(m.gpu.uso) : undefined }, { id: "threads", nome: "Threads", largura: "78px", num: true, total: num(m.threads) }, { id: "alcas", nome: "Alças", largura: "82px", num: true, total: num(m.alcas) },
  ];
  return tudo.filter((c) => tem(c.id));
});
// Janela estreita: as que menos importam saem primeiro, para o nome não sumir.
const quadro = ref<HTMLElement>(), largo = ref(900), medida: Record<string, number> = { alcas: 1010, threads: 930, es: 700, disco: 790, rede: 700, gpu: 600, pid: 540 };
const olho = new ResizeObserver(() => { const e = quadro.value?.querySelector(".tabela-pulso"); if (e) largo.value = e.clientWidth; });
onMounted(() => { if (quadro.value) olho.observe(quadro.value); });
onBeforeUnmount(() => olho.disconnect());
const quer = (c: string) => !config.value.pulso.colunas.includes(c), tem = (c: string) => quer(c) && largo.value >= (medida[c] ?? 0) - config.value.pulso.colunas.reduce((a, x) => a + (medida[x] > (medida[c] ?? 0) ? 0 : 75), 0);
const trocarColuna = (c: string) => void mudar({ pulso: { colunas: quer(c) ? [...config.value.pulso.colunas, c] : config.value.pulso.colunas.filter((x) => x !== c) } });
const menuDasColunas = (e: MouseEvent) => abrirMenu(e, ([["pid", "PID"], ...(comAdmin.value ? ([["disco", "Disco"], ["rede", "Rede"]] as const) : ([["es", "E/S"]] as const)), ["gpu", "GPU"], ["threads", "Threads"], ["alcas", "Alças"]] as const).map(([id, nome]) => ({ nome: `${quer(id) ? "Esconder" : "Mostrar"} ${nome}`, icone: quer(id) ? "fechar" : "mais", fazer: () => trocarColuna(id) })));
/** Quanto mais pesa, mais forte a cor da célula. */
const forca = (cor: string, parte: number) => (parte < 0.02 ? undefined : { background: `color-mix(in srgb, var(--cor-${cor}) ${Math.round(Math.min(1, parte) * 46)}%, transparent)` });
</script>

<template>
  <section class="cartoes-pulso">
    <article style="--cor: var(--cor-cpu)"><h3>Processador</h3><p><b>{{ num(pc.cpu) }}</b>%</p><small>{{ num(pc.mhz / 1000, 2) }} GHz{{ pc.cpuGraus !== null ? `, ${num(pc.cpuGraus)} °C` : "" }}</small><Grafico nome="Processador no último minuto" :valores="passado.map((m) => m.cpu)" :cabem="61" /></article>
    <article style="--cor: var(--cor-mem)"><h3>Memória</h3><p><b>{{ num(pc.mem / 2 ** 30, 1) }}</b>/ {{ num(pc.memTotal / 2 ** 30, 0) }} GB</p><small>{{ num((pc.mem / pc.memTotal) * 100) }}% em uso</small><Grafico nome="Memória no último minuto" :valores="passado.map((m) => m.mem)" :max="pc.memTotal" :cabem="61" /></article>
    <article style="--cor: var(--cor-disco)"><h3>Discos</h3><p><b>{{ porSegundo(discoTotal(pc)) }}</b></p><small>{{ [...pc.discos].sort((a, b) => b.uso - a.uso).slice(0, 1).map((d) => `${d.nome} ${num(d.uso)}% ocupado`)[0] }}</small><Grafico nome="Discos no último minuto" :valores="passado.map(discoTotal)" :max="alto(discoTotal, 5e6)" :cabem="61" /></article>
    <article style="--cor: var(--cor-rede)"><h3>Rede</h3><p><b>{{ porSegundo(pc.desce + pc.sobe) }}</b></p><small>Desce {{ porSegundo(pc.desce) }}, sobe {{ porSegundo(pc.sobe) }}</small><Grafico nome="Rede no último minuto" :valores="passado.map((m) => m.desce + m.sobe)" :max="alto((m) => m.desce + m.sobe, 5e5)" :cabem="61" /></article>
    <article v-if="pc.gpu" style="--cor: var(--cor-gpu)"><h3>Placa de vídeo</h3><p><b>{{ num(pc.gpu.uso) }}</b>%</p><small>{{ [pc.gpu.graus && `${pc.gpu.graus} °C`, pc.gpu.watts && `${num(pc.gpu.watts)} W`].filter(Boolean).join(", ") || pc.gpu.nome }}</small><Grafico nome="Placa de vídeo no último minuto" :valores="passado.map((m) => m.gpu?.uso ?? 0)" :cabem="61" /></article>
  </section>
  <div class="faixa-pulso">
    <div class="opcoes-pulso" role="radiogroup" aria-label="Como mostrar"><button v-for="v in vistas" :key="v.id" role="radio" :aria-checked="vista === v.id" :title="v.nome" :aria-label="v.nome" @click="vista = v.id"><Icone :nome="v.icone" /></button></div>
    <div class="opcoes-pulso" role="radiogroup" aria-label="Quais mostrar"><button v-for="f in filtros" :key="f.id" role="radio" :aria-checked="filtro === f.id" @click="filtro = f.id">{{ f.nome }}</button></div>
    <span class="estica" /><button class="so-icone" title="Colunas" aria-label="Colunas" @click="menuDasColunas"><Icone nome="reticencias" /></button>
  </div>
  <div ref="quadro" class="com-lado">
    <Tabela nome="Processos" :linhas="itens" :colunas="colunas" :ordem="ordem" :desce="desce" :escolhida="escolhido" vazia="Ninguém com esse nome está aberto." @pointermove="mexeu" @pointerleave="parada = false" @wheel.passive="mexeu" @ordenar="porColuna" @escolher="(i) => (escolhido = i.id)" @abrir="abrirOuFechar" @menu="(e, i) => abrirMenu(e, menuDe(i, () => fim(i)))" @tecla="tecla">
      <template #default="{ l }">
        <span class="com-icone nome-processo" :style="{ paddingLeft: `${8 + l.nivel * 18}px` }"><button v-if="l.abre" :aria-label="l.aberto ? 'Fechar' : 'Abrir'" @click.stop="abrirOuFechar(l)"><Icone :nome="l.aberto ? 'baixo' : 'direita'" :tamanho="12" /></button><i v-else /><IconeApp v-if="l.exe" :id="icone(l.exe)" :tamanho="18" /><Icone v-else nome="engrenagem" :tamanho="18" /><span>{{ l.nome }}</span><em v-if="l.ps.length > 1">{{ l.ps.length }}</em><em v-if="l.travado !== undefined" class="ruim">Não responde{{ l.travado > 2 ? ` há ${l.travado}s` : "" }}</em><em v-else-if="l.parado">Suspenso</em><small>{{ l.ps[0].janelas?.length && l.ps.length === 1 ? l.ps[0].janelas[0] : l.sub }}</small></span>
        <span v-if="tem('pid')" class="num fraco">{{ l.pid || "" }}</span>
        <span class="num" :class="{ zero: l.cpu < 0.05 }" :style="forca('cpu', l.cpu / 40)">{{ pct(l.cpu) }}</span>
        <span class="num" :style="forca('mem', l.mem / (pc.memTotal * 0.12))">{{ bytes(l.mem) }}</span>
        <span v-if="!comAdmin && tem('es')" class="num" :class="{ zero: l.es < 512 }" :style="forca('disco', l.es / 3e7)">{{ porSegundo(l.es) }}</span>
        <template v-if="comAdmin"><span v-if="tem('disco')" class="num" :class="{ zero: l.disco < 512 }" :style="forca('disco', l.disco / 3e7)">{{ porSegundo(l.disco) }}</span><span v-if="tem('rede')" class="num" :class="{ zero: l.rede < 512 }" :style="forca('rede', l.rede / 5e6)">{{ porSegundo(l.rede) }}</span></template>
        <span v-if="tem('gpu')" class="num" :class="{ zero: l.gpu < 0.05 }" :style="forca('gpu', l.gpu / 60)">{{ pct(l.gpu) }}</span>
        <span v-if="tem('threads')" class="num fraco">{{ num(l.threads) }}</span>
        <span v-if="tem('alcas')" class="num fraco">{{ num(l.alcas) }}</span>
      </template>
    </Tabela>
    <Lado :item="atual" @encerrar="atual && fim(atual)" />
  </div>
</template>

<style>
.cartoes-pulso { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 8px }
.cartoes-pulso article { position: relative; display: grid; align-content: start; height: 92px; padding: 10px 14px; overflow: hidden; border-radius: var(--raio-campo); background: var(--campo); isolation: isolate }
.cartoes-pulso h3 { font-size: var(--letra-2); font-weight: 500; color: var(--cor) }
.cartoes-pulso p { white-space: nowrap; color: var(--texto-2) }
.cartoes-pulso b { margin-right: 4px; font-size: 22px; font-weight: 500; line-height: 30px; color: var(--texto); font-variant-numeric: tabular-nums }
.cartoes-pulso small { font-size: var(--letra-2); color: var(--texto-2); overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.cartoes-pulso svg { position: absolute; z-index: -1; inset: auto 0 0; height: 56px; opacity: 0.6 }
.nome-processo button { flex: none; width: 18px; height: 22px; margin-left: -4px; border-radius: 4px; background: none; box-shadow: none }
.nome-processo button:hover { background: var(--botao-foco) }
.nome-processo i { flex: none; width: 14px }
.nome-processo > svg { flex: none; opacity: 0.7 }
.nome-processo em { flex: none; padding: 0 7px; font-style: normal; font-size: var(--letra-2); line-height: 18px; border-radius: 9px; background: var(--botao); color: var(--texto-2) }
.nome-processo .ruim { background: color-mix(in srgb, var(--alerta) 30%, transparent); color: var(--texto) }
.nome-processo small { flex: 0 1000 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2); opacity: 0.75 }
.com-lado { display: grid; grid-template-columns: minmax(0, 1fr) 268px; gap: 8px; min-height: 0 }
@media (max-width: 899px) { .com-lado { grid-template-columns: minmax(0, 1fr) } .lado-pulso { display: none } }
</style>
