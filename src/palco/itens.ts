// O que aparece no Palco: jogos das lojas e apps, juntos.
import type { App } from "../config";
import type { Jogo } from "../ponte";

import type { Medidas } from "../ponte";
/** O que há para mostrar, sem buraco para o que este PC não mede. */
export function linhaDeMedidas(m: Medidas): [string, string][] {
  const parte = (uso: number | null, graus: number | null) => [uso == null ? "" : `${Math.round(uso * 100)}%`, graus == null ? "" : `${Math.round(graus)}°`].filter(Boolean).join(" ");
  return ([["FPS", m.fps == null ? "" : String(Math.round(m.fps))], ["Placa", parte(m.placa, m.grausPlaca)], ["Processador", parte(m.processador, m.grausProcessador)]] as [string, string][]).filter(([, v]) => v);
}

export interface Item { id: string; nome: string; sobre: string; icone: string; jogo?: Jogo }
const DIA = 86400;
/** "Hoje", "Ontem", "Há 5 dias" ou a data. */
export function quando(segundos: number | null | undefined, agora = Date.now() / 1000): string {
  if (!segundos) return "";
  const meiaNoite = new Date(agora * 1000); meiaNoite.setHours(0, 0, 0, 0);
  const dias = Math.ceil((meiaNoite.getTime() / 1000 - segundos) / DIA);
  return dias <= 0 ? "Hoje" : dias === 1 ? "Ontem" : dias < 30 ? `Há ${dias} dias` : new Date(segundos * 1000).toLocaleDateString("pt-BR", { day: "numeric", month: "short", year: "numeric" });
}
export const tempo = (min: number | null | undefined) => (!min ? "" : min < 60 ? `${min} min` : min < 600 ? `${Math.floor(min / 60)} h ${min % 60 ? `${min % 60} min` : ""}`.trim() : `${Math.round(min / 60)} h`);
export const doJogo = (j: Jogo): Item => ({ id: j.id, nome: j.nome, sobre: j.loja, icone: j.icone, jogo: j });
export const doApp = (a: App): Item => ({ id: a.id, nome: a.nome, sobre: "App", icone: a.id });
/** O que foi usado por último vem antes. Jogo nunca aberto fica no fim, para a tela não nascer vazia. */
export function continuar(jogos: Jogo[], apps: App[], usos: Record<string, number>, maximo = 12): Item[] {
  const v = [...jogos.map((j) => ({ i: doJogo(j), t: j.ultima ?? 0 })), ...apps.filter((a) => usos[a.id]).map((a) => ({ i: doApp(a), t: usos[a.id] }))];
  return v.sort((a, b) => b.t - a.t).slice(0, maximo).map((x) => x.i);
}
const simples = (t: string) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
/** Quem começa com o texto vem antes de quem só tem ele no meio. */
export function procurar(itens: Item[], texto: string, maximo = 4): Item[] {
  const t = simples(texto.trim());
  if (!t) return [];
  const peso = (n: string) => (n.startsWith(t) ? 0 : n.split(/\s+/).some((p) => p.startsWith(t)) ? 1 : n.includes(t) ? 2 : 3);
  return itens.map((i) => ({ i, p: peso(simples(i.nome)) })).filter((x) => x.p < 3).sort((a, b) => a.p - b.p || a.i.nome.length - b.i.nome.length).slice(0, maximo).map((x) => x.i);
}
