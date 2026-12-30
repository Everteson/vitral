// A árvore de cortes de uma tela, igual à de `src-tauri/src/encaixe.rs`. Sem nada da página, para dar para testar sozinho.
import type { PedacoDeTela } from "../config";
export type Quadro = [x: number, y: number, l: number, a: number];
/** Por onde se chega numa parte: 0 é a primeira do corte, 1 a segunda. */
export type Caminho = number[];
const FUNDO = 5;
export const inteira = (): PedacoDeTela => ({ corte: "", em: 0.5, partes: [] });
const cortada = (p: PedacoDeTela, fundo: number) => (p.corte === "v" || p.corte === "h") && p.partes.length === 2 && fundo < FUNDO;
const preso = (v: number) => Math.min(0.9, Math.max(0.1, v));

export interface Pedaco { onde: Caminho; area: Quadro }
export interface Risco extends Pedaco { corte: "v" | "h" }
/** As partes, na mesma ordem do Rust, e os riscos entre elas com a área que cada um divide. */
export function abrir(p: PedacoDeTela): { partes: Pedaco[]; riscos: Risco[] } {
  const partes: Pedaco[] = [], riscos: Risco[] = [];
  const anda = (q: PedacoDeTela, [x, y, l, a]: Quadro, onde: Caminho) => {
    if (!cortada(q, onde.length)) return void partes.push({ onde, area: [x, y, l, a] });
    const e = preso(q.em), v = q.corte === "v";
    riscos.push({ onde, corte: q.corte as "v" | "h", area: [x, y, l, a] });
    anda(q.partes[0], v ? [x, y, l * e, a] : [x, y, l, a * e], [...onde, 0]);
    anda(q.partes[1], v ? [x + l * e, y, l * (1 - e), a] : [x, y + a * e, l, a * (1 - e)], [...onde, 1]);
  };
  anda(p, [0, 0, 1, 1], []);
  return { partes, riscos };
}
/** Troca o que está nesse caminho, sem mexer no original. */
export function trocar(p: PedacoDeTela, onde: Caminho, f: (q: PedacoDeTela) => PedacoDeTela): PedacoDeTela {
  if (!onde.length) return f(p);
  const [n, ...resto] = onde;
  return { ...p, partes: p.partes.map((q, i) => (i === n ? trocar(q, resto, f) : q)) };
}
export const cortar = (p: PedacoDeTela, onde: Caminho, corte: "v" | "h") => (onde.length >= FUNDO ? p : trocar(p, onde, () => ({ corte, em: 0.5, partes: [inteira(), inteira()] })));
/** Tira a parte, e a vizinha do mesmo corte fica com o lugar dela. */
export function tirar(p: PedacoDeTela, onde: Caminho): PedacoDeTela { return onde.length ? trocar(p, onde.slice(0, -1), (q) => q.partes[1 - onde[onde.length - 1]]) : p; }
/** Gruda nas medidas de sempre quando passa perto. */
export function mover(p: PedacoDeTela, onde: Caminho, em: number): PedacoDeTela { const perto = [0.25, 1 / 3, 0.5, 2 / 3, 0.75].find((v) => Math.abs(v - em) < 0.012); return trocar(p, onde, (q) => ({ ...q, em: preso(perto ?? em) })); }
