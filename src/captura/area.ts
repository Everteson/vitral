// As contas do recorte, em pixels da tela. Sem nada da página, para dar para testar sozinho.
export interface Area { x: number; y: number; l: number; a: number }
const prender = (v: number, max: number) => Math.min(max, Math.max(0, v));
/** De um canto ao outro, em qualquer direção. Os dois pontos entram no recorte. */
export function entre(x1: number, y1: number, x2: number, y2: number, largura: number, altura: number): Area {
  const [e, d] = [prender(Math.min(x1, x2), largura - 1), prender(Math.max(x1, x2), largura - 1)], [t, b] = [prender(Math.min(y1, y2), altura - 1), prender(Math.max(y1, y2), altura - 1)];
  return { x: e, y: t, l: d - e + 1, a: b - t + 1 };
}
/** A janela mais da frente que tem este ponto. A lista já vem da frente para trás. */
export function janelaEm(janelas: number[][], x: number, y: number): Area | undefined {
  const j = janelas.find(([e, t, l, a]) => x >= e && x < e + l && y >= t && y < t + a);
  return j && { x: j[0], y: j[1], l: j[2], a: j[3] };
}
export const hex = (r: number, g: number, b: number) => `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
/** A lupa foge do mouse: fica embaixo à direita, e troca de lado perto da beirada. */
export const lupaEm = (x: number, y: number, largura: number, altura: number, l: number, a: number, vao = 22) => ({ x: x + vao + l > largura ? x - vao - l : x + vao, y: y + vao + a > altura ? y - vao - a : y + vao });
