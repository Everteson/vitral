import type { Aviso } from "../ponte";
/** `avisos` nunca é vazio, e o primeiro é o mais novo. */
export interface Grupo { id: string; avisos: Aviso[] }
/** Junta por app, sem perder a ordem: o app do aviso mais novo vem primeiro. */
export function agrupar(avisos: Aviso[], juntar: boolean): Grupo[] {
  if (!juntar) return avisos.map((a) => ({ id: String(a.id), avisos: [a] }));
  const m = new Map<string, Aviso[]>();
  for (const a of avisos) { const k = a.appId || a.app; const g = m.get(k); if (g) g.push(a); else m.set(k, [a]); }
  return [...m].map(([id, l]) => ({ id, avisos: l }));
}
