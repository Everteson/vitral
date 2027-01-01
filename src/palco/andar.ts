// Andar pela tela com as setas: do que está em foco para o vizinho mais perto naquela direção.
export type Direcao = "cima" | "baixo" | "esquerda" | "direita";
export interface Caixa { x: number; y: number; w: number; h: number }

/** O índice do vizinho, ou -1. Para os lados só vale quem está na mesma linha. */
export function vizinho(de: Caixa, todos: Caixa[], d: Direcao): number {
  const deitado = d === "esquerda" || d === "direita", s = d === "esquerda" || d === "cima" ? -1 : 1;
  const cx = de.x + de.w / 2, cy = de.y + de.h / 2;
  let melhor = -1, menor = Infinity;
  todos.forEach((q, i) => {
    const x = q.x + q.w / 2 - cx, y = q.y + q.h / 2 - cy, frente = (deitado ? x : y) * s, lado = Math.abs(deitado ? y : x);
    if (frente < 4 || (deitado && lado > Math.max(q.h, de.h) * 0.7)) return;
    // Para cima e para baixo, primeiro a linha mais próxima; nela, quem está mais alinhado.
    const conta = deitado ? frente + lado * 2 : frente * 3 + lado;
    if (conta < menor) { menor = conta; melhor = i; }
  });
  return melhor;
}
export const caixaDe = (e: Element): Caixa => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; };
/** Por cima de um jogo, o painel aparece sem tomar o foco do Windows, e a página não avisa que o foco dela mudou. */
export function ir(e?: HTMLElement | null): void {
  if (!e) return;
  e.focus({ preventScroll: true });
  if (!document.hasFocus()) e.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
}
/** Leva o foco. Falso quando não há ninguém para aquele lado. */
export function andar(raiz: Element, d: Direcao): boolean {
  const v = [...raiz.querySelectorAll<HTMLElement>("[data-f]:not(:disabled)")], a = document.activeElement;
  if (!a || !v.includes(a as HTMLElement)) { ir(v[0]); return v.length > 0; }
  const outros = v.filter((e) => e !== a), i = vizinho(caixaDe(a), outros.map(caixaDe), d);
  ir(outros[i]);
  return i >= 0;
}
