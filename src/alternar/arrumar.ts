/** A maior altura de miniatura em que todas cabem. `larguras` muda com ela; cada cartão tem borda e, em cima, o nome. */
export interface Medida { altura: number; larguras: number[] }
export const BORDA = 10, NOME = 34, VAO = 8;
export function arrumar(proporcoes: number[], largura: number, altura: number): Medida {
  const tentar = (a: number): Medida & { cabe: boolean } => {
    // Nome precisa de um mínimo de largura para dar para ler.
    const larguras = proporcoes.map((p) => Math.round(Math.max(120, p * a))), util = largura - VAO;
    let linhas = 1, x = 0;
    for (const l of larguras) { const c = l + BORDA * 2 + VAO; if (x && x + c > util + VAO) { linhas++; x = 0; } x += c; }
    return { altura: a, larguras, cabe: linhas * (a + NOME + BORDA + VAO) + VAO <= altura };
  };
  // Com poucas janelas não precisa ser enorme.
  for (let a = 190; a > 60; a -= 10) { const m = tentar(a); if (m.cabe) return m; }
  return tentar(60);
}
/** Seta para cima ou para baixo: o cartão mais perto na outra linha. Para os lados, o vizinho. */
export function vizinho(caixas: { x: number; y: number; w: number; h: number }[], de: number, dx: number, dy: number): number {
  const n = caixas.length;
  if (dx) return (de + dx + n) % n;
  const c = caixas[de], meio = c.x + c.w / 2;
  let melhor = de, menor = Infinity;
  caixas.forEach((b, i) => { const d = (b.y - c.y) * dy; if (d < c.h / 2) return; const dist = d * 10 + Math.abs(b.x + b.w / 2 - meio); if (dist < menor) { menor = dist; melhor = i; } });
  return melhor;
}
