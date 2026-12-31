// Cotação do Banco Central Europeu, pela Frankfurter: gratuita e sem conta. Só pergunta quando alguém procura por dinheiro no Iniciar,
// e pede sempre a lista inteira: o valor e as moedas da pessoa não saem do PC.
import type { Cotacao } from "./iniciar/fazer";

const LUGAR = "cotacao", VALE = 6 * 3600_000;
let guardada: (Cotacao & { lida: number }) | null = null, pedindo: Promise<Cotacao | null> | null = null, tentou = 0;
try { guardada = JSON.parse(localStorage.getItem(LUGAR) ?? "null"); } catch { /* a de antes veio estragada: pede outra */ }

/** Sem internet, vale a última: a tela mostra de que dia ela é. */
export function lerCotacao(): Promise<Cotacao | null> {
  if ((guardada && Date.now() - guardada.lida < VALE) || Date.now() - tentou < 30_000) return Promise.resolve(guardada);
  return (pedindo ??= (async () => {
    tentou = Date.now();
    try {
      const r = await fetch("https://api.frankfurter.dev/v1/latest?base=EUR", { signal: AbortSignal.timeout(8000) });
      const j = (await r.json()) as { date: string; rates: Record<string, number> };
      if (r.ok && /^\d{4}-\d\d-\d\d$/.test(j.date) && j.rates.BRL > 0) { guardada = { dia: j.date, vale: { ...j.rates, EUR: 1 }, lida: Date.now() }; localStorage.setItem(LUGAR, JSON.stringify(guardada)); }
    } catch { /* fica a de antes */ }
    pedindo = null;
    return guardada;
  })());
}
