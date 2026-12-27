/** Controle deslizante manda dezenas de valores por segundo. Aqui vai um por vez, e sempre o mais novo. */
export function suave<T>(enviar: (v: T) => Promise<unknown>) {
  let indo = false, proximo: { v: T } | null = null;
  return async (v: T) => {
    proximo = { v };
    if (indo) return;
    indo = true;
    while (proximo) { const agora: { v: T } = proximo; proximo = null; await enviar(agora.v).catch(() => {}); }
    indo = false;
  };
}
