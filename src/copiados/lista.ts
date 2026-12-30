// O que a lista mostra de cada item. Sem nada da tela, para dar para testar sozinho.
import { limpar } from "../iniciar/busca";

export interface Copiado { id: number; quando: number; tipo: "texto" | "imagem" | "arquivos"; fixo: boolean; texto: string; quantos: number; largura: number; altura: number; app: string; nomeApp: string }
export type Filtro = "tudo" | "texto" | "imagem" | "arquivos";

export const nomeDe = (c: string) => c.slice(c.lastIndexOf("\\") + 1) || c;
/** Um endereço sozinho, e não um texto que tem um endereço no meio. */
export const link = (t: string) => { const s = t.trim(); return /^https?:\/\/\S+$/i.test(s) && s.length < 2000 ? s : ""; };
/** `#a1b2c3` e parecidos ganham uma amostra da cor. */
export const cor = (t: string) => { const s = t.trim(); return /^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(s) ? s : ""; };
/** O texto em poucas linhas, sem as vazias. Código guarda o recuo de uma linha para a outra. */
export function resumo(t: string): string {
  const l = t.slice(0, 600).split(/\r?\n/).filter((x) => x.trim()).slice(0, 3), recuo = Math.min(...l.map((x) => x.search(/\S/)));
  return l.map((x) => x.slice(recuo).trimEnd()).join("\n");
}
/** O ícone sai do tipo, que não depende de o arquivo ainda estar lá. Programa e atalho têm o próprio, e pasta não tem final. */
export function iconeDe(caminho: string): string { const f = /\.[^.\\]{1,12}$/.exec(caminho)?.[0].toLowerCase(); return f && ![".exe", ".lnk", ".ico", ".url"].includes(f) ? `tipo:${f}` : `exe:${caminho}`; }

/** Cada palavra tem que estar em algum lugar. Fixados primeiro, e dentro de cada grupo o mais novo. */
export function filtrar(lista: Copiado[], busca: string, filtro: Filtro): Copiado[] {
  const palavras = limpar(busca).split(/\s+/).filter(Boolean);
  const v = lista.filter((i) => filtro === "tudo" || i.tipo === filtro).filter((i) => {
    if (!palavras.length) return true;
    const onde = limpar(`${i.texto} ${i.nomeApp} ${i.tipo === "imagem" ? `imagem print foto ${i.largura}x${i.altura}` : ""}`);
    return palavras.every((p) => onde.includes(p));
  });
  return [...v.filter((i) => i.fixo), ...v.filter((i) => !i.fixo)];
}
export function faz(quando: number, agora: number): string {
  const min = Math.floor((agora - quando) / 60000);
  if (min < 1) return "agora";
  if (min < 60) return `${min} min`;
  const dia = (t: number) => { const d = new Date(t); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };
  const dias = Math.round((dia(agora) - dia(quando)) / 86400000), hora = new Date(quando).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  return dias === 0 ? hora : dias === 1 ? `ontem, ${hora}` : new Date(quando).toLocaleDateString("pt-BR", { day: "numeric", month: "short" }).replace(".", "");
}
