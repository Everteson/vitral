// O ícone de cada app, para a janela inteira. Logo que o PC liga, o Windows às vezes ainda não sabe responder:
// quem falhou é pedido de novo, cada vez com mais calma, em vez de ficar sem ícone até fechar o app.
import { reactive } from "vue";
import { appIcone, ouvir } from "./ponte";

/** Segundos até cada nova tentativa. Depois da última é porque não tem mesmo. */
export const ESPERAS = [1, 3, 8, 20, 60, 300];
/** O mesmo ícone com mais pontos, para quem desenha grande. */
export const GRANDE = "grande:";
export const icones = reactive(new Map<string, string | null>());
const pedidos = new Map<string, Promise<void>>();

async function tentar(id: string, vez: number): Promise<void> {
  const x = await appIcone(id).catch(() => null);
  if (x) icones.set(id, x);
  else if (vez < ESPERAS.length) setTimeout(() => void tentar(id, vez + 1), ESPERAS[vez] * 1000);
}
// A pessoa trocou o ícone de um app: quem já mostrava pede de novo.
ouvir("icone_mudou", (id) => { for (const x of [id, GRANDE + id]) if (pedidos.has(x)) void tentar(x, 0); });
/** Termina na primeira resposta, tendo ícone ou não. */
export function pedirIcone(id: string): Promise<void> {
  let p = pedidos.get(id);
  if (!p) { icones.set(id, null); pedidos.set(id, (p = tentar(id, 0))); }
  return p;
}
