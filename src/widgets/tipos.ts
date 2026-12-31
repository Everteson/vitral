// O que cada widget é, sem nada da tela. Um tipo novo: uma linha aqui, um componente nesta pasta e outra linha em `Widgets.vue`.
import type { Widget } from "../config";
import type { NomeIcone } from "../Icone.vue";

export type Tam = "p" | "m" | "g";
export type Tipo = "relogio" | "clima" | "musica" | "pc" | "notas" | "calendario" | "atalhos";
export const tipos: { id: Tipo; nome: string; sobre: string; icone: NomeIcone; tam: Tam }[] = [
  { id: "relogio", nome: "Relógio", sobre: "De números ou de ponteiros, com a data.", icone: "relogio", tam: "p" },
  { id: "clima", nome: "Clima", sobre: "Agora e as próximas horas.", icone: "clima", tam: "m" },
  { id: "musica", nome: "Música", sobre: "O que está tocando, com os controles.", icone: "tocar", tam: "m" },
  { id: "pc", nome: "PC", sobre: "Processador, memória, placa de vídeo e disco.", icone: "pulso", tam: "m" },
  { id: "notas", nome: "Notas", sobre: "As próximas, com o dia e a hora.", icone: "lapis", tam: "m" },
  { id: "calendario", nome: "Calendário", sobre: "O dia, a semana ou o mês, com o que tem nota.", icone: "agenda", tam: "g" },
  { id: "atalhos", nome: "Atalhos", sobre: "Os apps que você escolher.", icone: "app", tam: "p" },
];
export const nomeDoTam: Record<Tam, string> = { p: "Pequeno", m: "Médio", g: "Grande" };
/** Os três tamanhos se encaixam: dois pequenos e o vão dão um médio. */
export const VAO = 10, BEIRA = 20, LADO = 160;
const LARGO = LADO * 2 + VAO;
export const medida = (tam: string): [number, number] => [tam === "p" ? LADO : LARGO, tam === "g" ? LARGO : LADO];

export interface Lugar { x: number; y: number }
export interface Espaco { largura: number; altura: number }
const preso = (v: number, max: number) => Math.round(Math.max(0, Math.min(v, Math.max(0, max))));
/** Dentro da tela, mesmo que ela tenha encolhido. */
export function prender(l: Lugar, tam: string, e: Espaco): Lugar { const [w, h] = medida(tam); return { x: preso(l.x, e.largura - w), y: preso(l.y, e.altura - h) }; }
const PUXA = 9;
/** Perto do vizinho ou da beirada, ele encosta sozinho, com o mesmo vão. */
export function encostar(l: Lugar, tam: string, outros: Widget[], e: Espaco): Lugar {
  const [w, h] = medida(tam);
  const melhor = (v: number, alvos: number[]) => alvos.reduce((m, a) => (Math.abs(a - v) < Math.abs(m - v) && Math.abs(a - v) <= PUXA ? a : m), v + PUXA + 1);
  const xs = [BEIRA, e.largura - w - BEIRA, (e.largura - w) / 2], ys = [BEIRA, e.altura - h - BEIRA];
  for (const o of outros) {
    const [ow, oh] = medida(o.tam);
    // Só puxa para quem está do lado, e não para um do outro canto da tela.
    if (l.y < o.y + oh + VAO + PUXA && l.y + h > o.y - VAO - PUXA) xs.push(o.x + ow + VAO, o.x - w - VAO, o.x, o.x + ow - w);
    if (l.x < o.x + ow + VAO + PUXA && l.x + w > o.x - VAO - PUXA) ys.push(o.y + oh + VAO, o.y - h - VAO, o.y, o.y + oh - h);
  }
  const x = melhor(l.x, xs), y = melhor(l.y, ys);
  return prender({ x: x === l.x + PUXA + 1 ? l.x : x, y: y === l.y + PUXA + 1 ? l.y : y }, tam, e);
}
/** O primeiro lugar livre, de cima para baixo e da direita para a esquerda: os ícones do Windows começam na esquerda. */
export function vaga(tam: string, outros: Widget[], e: Espaco): Lugar {
  const [w, h] = medida(tam), passo = LADO + VAO;
  for (let x = e.largura - w - BEIRA; x >= BEIRA; x -= passo) for (let y = BEIRA + 40; y + h <= e.altura - 100; y += passo) {
    if (!outros.some((o) => { const [ow, oh] = medida(o.tam); return x < o.x + ow + VAO && x + w + VAO > o.x && y < o.y + oh + VAO && y + h + VAO > o.y; })) return { x, y };
  }
  return prender({ x: e.largura / 2 - w / 2, y: e.altura / 2 - h / 2 }, tam, e);
}
