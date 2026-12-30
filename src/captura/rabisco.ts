// Os rabiscos do editor, guardados como desenho e não como pontos: dá para desfazer qualquer um. Medidas em pixels da imagem.
export type Ferramenta = "caneta" | "marca" | "seta" | "caixa" | "texto" | "borrar";
export interface Rabisco { tipo: Ferramenta; cor: string; grosso: number; pontos: [number, number][]; texto?: string }
export const cores = ["#ff4d4d", "#ff9f1a", "#ffd60a", "#34c759", "#3b9dff", "#ffffff", "#111111"];

/** Os cantos, em ordem: esquerda, topo, largura, altura. */
export function caixaDe(p: [number, number][]): [number, number, number, number] { const [[a, b], [c, d]] = [p[0], p[p.length - 1]]; return [Math.min(a, c), Math.min(b, d), Math.abs(c - a), Math.abs(d - b)]; }
/** As três pontas da seta. Seta curta ganha ponta menor, para não virar um triângulo. */
export function ponta([x1, y1]: [number, number], [x2, y2]: [number, number], grosso: number): [number, number][] {
  const t = Math.min(grosso * 4.5, Math.hypot(x2 - x1, y2 - y1) * 0.6), ang = Math.atan2(y2 - y1, x2 - x1), de = (g: number): [number, number] => [x2 - t * Math.cos(ang + g), y2 - t * Math.sin(ang + g)];
  return [de(0.5), [x2, y2], de(-0.5)];
}
/** Troca cada quadrado pela média dele. O que estava embaixo não vai na imagem que sai. */
export function borrar(px: Uint8ClampedArray, l: number, a: number, lado: number) {
  for (let y = 0; y < a; y += lado) for (let x = 0; x < l; x += lado) {
    const s = [0, 0, 0], fx = Math.min(l, x + lado), fy = Math.min(a, y + lado); let n = 0;
    for (let v = y; v < fy; v++) for (let u = x; u < fx; u++) { const i = (v * l + u) * 4; s[0] += px[i]; s[1] += px[i + 1]; s[2] += px[i + 2]; n++; }
    for (let v = y; v < fy; v++) for (let u = x; u < fx; u++) { const i = (v * l + u) * 4; for (let c = 0; c < 3; c++) px[i + c] = s[c] / n; }
  }
}
export const letra = (grosso: number) => Math.round(12 + grosso * 4);

export function pintar(c: CanvasRenderingContext2D, r: Rabisco) {
  const p = r.pontos; if (!p.length) return;
  c.save(); c.strokeStyle = c.fillStyle = r.cor; c.lineWidth = r.grosso; c.lineCap = c.lineJoin = "round";
  if (r.tipo === "borrar") {
    const [x, y, l, a] = caixaDe(p).map(Math.round), e = Math.max(0, x), t = Math.max(0, y), w = Math.min(c.canvas.width, x + l) - e, h = Math.min(c.canvas.height, y + a) - t;
    if (w > 0 && h > 0) { const d = c.getImageData(e, t, w, h); borrar(d.data, w, h, Math.max(12, Math.round(Math.min(w, h) / 6))); c.putImageData(d, e, t); }
  } else if (r.tipo === "texto") {
    const g = letra(r.grosso); c.font = `600 ${g}px "Segoe UI", sans-serif`; c.textBaseline = "top"; c.lineWidth = Math.max(2, g / 7); c.strokeStyle = r.cor === "#111111" ? "#fffc" : "#000a";
    (r.texto ?? "").split("\n").forEach((l, n) => { c.strokeText(l, p[0][0], p[0][1] + n * g * 1.25); c.fillText(l, p[0][0], p[0][1] + n * g * 1.25); });
  } else if (r.tipo === "caixa") { const [x, y, l, a] = caixaDe(p); c.beginPath(); c.roundRect(x, y, l, a, Math.min(8, l / 2, a / 2)); c.stroke(); }
  else if (r.tipo === "seta") { const f = p[p.length - 1]; c.beginPath(); c.moveTo(...p[0]); c.lineTo(...f); c.stroke(); const [a, m, b] = ponta(p[0], f, r.grosso); c.beginPath(); c.moveTo(...a); c.lineTo(...m); c.lineTo(...b); c.stroke(); }
  else {
    // Marca-texto escurece em vez de cobrir, para a letra continuar aparecendo.
    if (r.tipo === "marca") { c.globalCompositeOperation = "multiply"; c.lineWidth = r.grosso * 5; c.lineCap = "butt"; c.globalAlpha = 0.75; }
    c.beginPath(); c.moveTo(...p[0]);
    if (p.length === 1) c.lineTo(p[0][0] + 0.1, p[0][1]); else for (let i = 1; i < p.length; i++) { const [x, y] = p[i], [u, v] = p[i - 1]; c.quadraticCurveTo(u, v, (u + x) / 2, (v + y) / 2); }
    c.stroke();
  }
  c.restore();
}
