// O que o Pulso está medindo, e o que todas as telas dele usam. Uma leitura por vez, no compasso que a pessoa escolheu.
import { computed, ref, shallowRef } from "vue";
import { config } from "../config";
import { pulsoEncerrar, pulsoLer, type Leitura, type Maquina, type Um } from "../ponte";

export const PONTOS = 61;
export const leitura = shallowRef<Leitura>(), passado = shallowRef<Maquina[]>([]), pausado = ref(false), erro = ref("");
export const passo = computed(() => Math.max(1, config.value.pulso.passo));
/** A tela aberta, o que está escrito na busca, e quem está escolhido na lista. */
export const tela = ref("processos"), busca = ref(""), escolhido = ref(""), alvo = ref("");

let relogio = 0, lendo = false, voltas = 0;
async function ler() {
  if (lendo) return;
  lendo = true;
  try {
    const l = await pulsoLer();
    leitura.value = l;
    // A primeira ainda não tem com o que comparar: ela mostra quem está aberto, mas não entra no gráfico.
    if (voltas++) passado.value = [...passado.value.slice(1 - PONTOS), l.pc];
    erro.value = "";
  } catch (e) { erro.value = `Não li os processos: ${e}`; }
  lendo = false;
}
export async function comecar() {
  const andar = async () => {
    clearTimeout(relogio);
    if (!pausado.value && document.visibilityState === "visible") await ler();
    relogio = window.setTimeout(andar, voltas < 2 ? 350 : passo.value * 1000);
  };
  document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") void andar(); });
  await andar();
}
export const parar = () => clearTimeout(relogio);
export const agoraMesmo = () => ler();

// ---------- números ----------
const casas = [0, 1, 2].map((n) => new Intl.NumberFormat("pt-BR", { minimumFractionDigits: n, maximumFractionDigits: n }));
export const num = (v: number, n = 0) => casas[n].format(v);
export const pct = (v: number) => (v < 0.05 ? "0" : `${num(v, v < 9.95 ? 1 : 0)}%`);
export function bytes(b: number, n = 1) {
  const u = ["B", "KB", "MB", "GB", "TB"]; let i = 0;
  while (b >= 1000 && i < u.length - 1) { b /= 1024; i++; }
  return `${num(b, i < 2 || b >= 100 ? 0 : n)} ${u[i]}`;
}
export const porSegundo = (b: number) => (b < 512 ? "0" : `${bytes(b)}/s`);
export function duracao(s: number) {
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  return d ? `${d}d ${h}h` : h ? `${h}h ${m}min` : m ? `${m}min` : `${Math.floor(s)}s`;
}
export const velocidade = (b: number) => (b >= 1e9 ? `${num(b / 1e9, b % 1e9 ? 1 : 0)} Gbps` : `${num(b / 1e6)} Mbps`);
export const discoTotal = (m: Maquina) => m.discos.reduce((a, d) => a + d.le + d.grava, 0);
export const icone = (exe: string) => (exe ? `exe:${exe}` : "");

// ---------- recados e perguntas ----------
export const recado = ref("");
let apagar = 0;
export function dizer(t: unknown) { recado.value = String(t); clearTimeout(apagar); apagar = window.setTimeout(() => (recado.value = ""), 6000); }
export interface Pergunta { titulo: string; texto: string; botao: string; cadeado?: boolean; responder: (sim: boolean) => void }
export const pergunta = shallowRef<Pergunta | null>(null);
export const perguntar = (p: Omit<Pergunta, "responder">) => new Promise<boolean>((r) => { pergunta.value = { ...p, responder: (sim) => { pergunta.value = null; r(sim); } }; });

/** Encerra depois de perguntar. O que for de administrador vira uma segunda pergunta, e quem aprova é a tela do Windows. */
export async function encerrar(nome: string, ps: { pid: number; criado: number }[], filhos = 0, aviso = "") {
  if (!ps.length) return;
  const n = ps.length + filhos, sim = await perguntar({ titulo: `Encerrar ${nome}?`, texto: `${n > 1 ? `São ${n} processos. ` : ""}O que não foi salvo nele se perde.${aviso ? ` ${aviso}` : ""}`, botao: "Encerrar" });
  if (!sim) return;
  try {
    let f = await pulsoEncerrar(ps.map((p) => [p.pid, p.criado]), filhos > 0, false);
    if (f.negados.length) {
      const pode = await perguntar({ titulo: "Precisa de administrador", texto: `${f.negados.length === 1 ? "Um processo" : `${f.negados.length} processos`} de ${nome} só um administrador encerra. O Windows vai pedir a sua aprovação.`, botao: "Continuar", cadeado: true });
      if (!pode) return void agoraMesmo();
      f = await pulsoEncerrar(f.negados, false, true);
    }
    dizer(f.falhas.length ? f.falhas[0] : `${nome} foi encerrado.`);
  } catch (e) { dizer(e); }
  void agoraMesmo();
}
/** Quantos nasceram dele, e deles. */
export function filhosDe(p: Um, todos: Um[]) {
  const v = [p];
  for (let i = 0; i < v.length; i++) for (const x of todos) if (x.pai === v[i].pid && x.criado >= v[i].criado && !v.includes(x)) v.push(x);
  return v.slice(1);
}
/** Vai para a lista, com este processo escolhido. */
export function mostrarProcesso(pid: number) { const p = leitura.value?.processos.find((x) => x.pid === pid); if (!p) return dizer("Esse processo já fechou."); busca.value = String(pid); escolhido.value = `p${p.pid}:${p.criado}`; tela.value = "processos"; }
export { inteiro as inteiroDe } from "../acervo/pasta";
