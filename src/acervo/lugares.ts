// O acesso rápido do Windows e os discos. O espaço livre muda, então é relido quando a janela volta para a frente.
import { reactive, ref, watch } from "vue";
import { acervoFixar, acervoLugares, ouvir, type Lugar } from "../ponte";
import { dizer, PC } from "./abas";
export const lugares = ref<Lugar[]>([]);
export async function lerLugares() { lugares.value = await acervoLugares().catch(() => lugares.value); }
export function cuidarDosLugares() { ouvir("lugares", lerLugares); addEventListener("focus", lerLugares); return lerLugares(); }
export const pastas = () => lugares.value.filter((l) => l.tipo === "fixa" || l.tipo === "frequente");
export const nuvens = () => lugares.value.filter((l) => l.tipo === "nuvem");
export const discos = () => lugares.value.filter((l) => l.total || ["disco", "solto", "cd", "rede"].includes(l.tipo));
export const estaFixada = (c: string) => lugares.value.some((l) => l.tipo === "fixa" && l.caminho.toLowerCase() === c.toLowerCase());
export const trocarFixada = (c: string) => acervoFixar(c, !estaFixada(c)).catch(dizer);
export const usado = (l: Lugar) => (l.total ? 1 - l.livre / l.total : 0);

/** "Downloads\\Notas", e não o caminho inteiro: começa no lugar conhecido mais perto. */
export function amigavel(c: string) {
  const l = lugares.value.filter((x) => c.toLowerCase() === x.caminho.toLowerCase() || c.toLowerCase().startsWith(x.caminho.toLowerCase().replace(/\\?$/, "\\"))).sort((a, b) => b.caminho.length - a.caminho.length)[0];
  return l ? [l.nome, c.slice(l.caminho.length).replace(/^\\/, "")].filter(Boolean).join("\\") : c;
}

// ---------- a árvore da lateral ----------
const GUARDADOS = "acervo-ramos";
const guardados = (): string[] => { try { return JSON.parse(localStorage.getItem(GUARDADOS) ?? "null") ?? [PC]; } catch { return [PC]; } };
/** Os ramos abertos, que continuam abertos na próxima vez. */
export const abertos = reactive(new Set(guardados()));
watch(abertos, () => localStorage.setItem(GUARDADOS, JSON.stringify([...abertos].slice(-60))));
export const trocarRamo = (c: string) => { if (!abertos.delete(c)) abertos.add(c); };
