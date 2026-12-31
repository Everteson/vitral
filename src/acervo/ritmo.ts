// O nome, a velocidade e quanto falta de cada cópia. Usado no cartão do Acervo e na ilha.
import type { Obra } from "../ponte";
import { inteiro, tamanho } from "./pasta";

export const nomes: Record<string, string> = { copiar: "Copiando", mover: "Movendo", lixeira: "Mandando para a Lixeira", apagar: "Apagando", atalho: "Criando atalhos", desfazer: "Desfazendo", refazer: "Refazendo", extrair: "Extraindo", compactar: "Compactando", voltar: "Restaurando", esvaziar: "Esvaziando a Lixeira" };
export const parte = (o: Obra) => (o.total ? o.bytes / o.total : o.quantos ? o.feitos / o.quantos : 0);

const ultimos = new Map<number, { bytes: number; ms: number }[]>();
/** Chamar a cada notícia nova. Guarda só os últimos 2 segundos de cada uma. */
export function anotarRitmo(lista: Obra[]) {
  for (const id of [...ultimos.keys()]) if (!lista.some((o) => o.id === id)) ultimos.delete(id);
  for (const o of lista) {
    const u = ultimos.get(o.id) ?? [];
    if (!o.total || (u.length && o.ms - u[u.length - 1].ms < 120)) continue;
    ultimos.set(o.id, [...u.filter((x) => o.ms - x.ms < 2000), { bytes: o.bytes, ms: o.ms }]);
  }
}
/** A média dos últimos 2 segundos: o disco anda aos trancos, e o número de cada instante só confunde. */
export function velocidade(o: Obra) { const u = ultimos.get(o.id) ?? [], a = u[0], b = u[u.length - 1]; return u.length > 1 && b.ms - a.ms > 300 ? ((b.bytes - a.bytes) / (b.ms - a.ms)) * 1000 : (o.bytes / Math.max(o.ms, 1)) * 1000; }
export function resto(o: Obra) {
  if (o.parada) return "Em pausa";
  const p = parte(o), s = p > 0.02 ? (o.ms / 1000) * (1 / p - 1) : 0, agora = o.total ? velocidade(o) : 0, v = !o.total ? "" : agora ? `${tamanho(agora)}/s` : "esperando o disco";
  return [o.quantos > 1 ? `${inteiro(o.feitos)} de ${inteiro(o.quantos)}` : "", v, s > 1 ? (s > 90 ? `faltam ${Math.round(s / 60)} min` : `faltam ${Math.ceil(s)} s`) : ""].filter(Boolean).join(", ");
}
