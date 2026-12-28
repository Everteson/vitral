// O tamanho das pastas. Só existe se somar tudo que tem dentro, então é feito uma pasta por vez, só das que estão à vista, e para quando a pessoa sai dali.
import { reactive, watch } from "vue";
import { acervoMedir, acervoPararDeMedir, type Soma } from "../ponte";
import { versao } from "./tarefas";
import { inteiro } from "./pasta";
const VALE = 5 * 60e3, sabidas = reactive(new Map<string, { soma: Soma | null; em: number }>());
const listas = new Map<number, string[]>();
let doPainel = "", agora = "";
const fresca = (c: string) => { const s = sabidas.get(c.toLowerCase()); return !!s && Date.now() - s.em < VALE; };
export const medirLista = (aba: number, v: string[]) => { if (v.length) listas.set(aba, v); else listas.delete(aba); void girar(); };
export const medirUma = (c: string) => { doPainel = c; void girar(); };
/** Indefinido enquanto conta. Nulo quando não deu para ler. */
export const somaDe = (c: string) => sabidas.get(c.toLowerCase())?.soma;
export const esquecerSomas = () => sabidas.clear();
async function girar() {
  const quer = [doPainel, ...[...listas.values()].flat()].filter((c) => c && !fresca(c));
  if (agora) { if (!quer.includes(agora)) void acervoPararDeMedir(); return; }
  if (!quer.length) return;
  const c = (agora = quer[0]);
  try { const s = await acervoMedir(c); if (s) sabidas.set(c.toLowerCase(), { soma: s, em: Date.now() }); } catch { sabidas.set(c.toLowerCase(), { soma: null, em: Date.now() }); }
  agora = "";
  void girar();
}
watch(versao, () => { esquecerSomas(); void girar(); });
const quantos = (n: number, um: string, varios: string) => `${inteiro(n)} ${n === 1 ? um : varios}`;
export const temDentro = (s: Soma) => [quantos(s.arquivos, "arquivo", "arquivos"), quantos(s.pastas, "pasta", "pastas")].join(", ") + (s.negadas ? ` (${quantos(s.negadas, "pasta não deixou", "pastas não deixaram")} ler)` : "");
