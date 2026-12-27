// Procura no nome, sem ligar para acento nem maiúscula. Sem nada da tela, para dar para testar sozinho.
export const limpar = (t: string) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();

/** Quanto maior, mais parecido; 0 é não achou. `extra` são outras palavras que levam até ele, e valem menos que o nome. */
export function nota(nome: string, busca: string, extra = ""): number {
  const q = limpar(busca), n = limpar(nome);
  if (!q) return 0;
  // Entre iguais, o nome mais curto costuma ser o certo: "Steam" antes de "Steam Support Center".
  const curto = 1 - Math.min(n.length, 90) / 100, palavras = n.split(/[^\p{L}\p{N}]+/u).filter(Boolean), partes = q.split(/\s+/);
  if (n === q) return 100;
  if (n.startsWith(q)) return 80 + curto;
  if (partes.every((p) => palavras.some((w) => w.startsWith(p)))) return 60 + curto;
  if (q.length > 1 && palavras.map((w) => w[0]).join("").startsWith(q)) return 50 + curto;
  if (n.includes(q)) return 30 + curto;
  const outras = limpar(extra).split(/\s+/);
  if (partes.every((p) => outras.some((w) => w.startsWith(p)) || palavras.some((w) => w.startsWith(p)))) return 20 + curto;
  return 0;
}
export function procurar<T>(lista: T[], busca: string, texto: (t: T) => [nome: string, extra?: string], maximo: number): T[] {
  return lista.map((t) => ({ t, n: nota(texto(t)[0], busca, texto(t)[1]) })).filter((x) => x.n > 0).sort((a, b) => b.n - a.n).slice(0, maximo).map((x) => x.t);
}
/** Em grupos pela primeira letra; o que não começa com letra fica em "#". */
export function porLetra<T extends { nome: string }>(lista: T[]): { letra: string; itens: T[] }[] {
  const m = new Map<string, T[]>();
  for (const a of lista) { const l = limpar(a.nome)[0]?.toUpperCase() ?? "#", k = /[A-Z]/.test(l) ? l : "#"; m.set(k, [...(m.get(k) ?? []), a]); }
  return [...m].sort(([a], [b]) => (a === "#" ? -1 : b === "#" ? 1 : a.localeCompare(b))).map(([letra, itens]) => ({ letra, itens }));
}
