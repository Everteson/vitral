// `npm run widgets`: confere onde os widgets caem na tela.
import assert from "node:assert/strict";
import { encostar, medida, prender, vaga } from "../src/widgets/tipos.ts";
const e = { largura: 1920, altura: 1040 }, w = (x, y, tam = "p") => ({ id: `${x}-${y}`, tipo: "relogio", tela: 0, x, y, tam, estilo: "", apps: null });
const dentro = (l, tam, t = e) => { const [a, b] = medida(tam); return l.x >= 0 && l.y >= 0 && l.x + a <= t.largura && l.y + b <= t.altura; };
assert.deepEqual([medida("p"), medida("m"), medida("g")], [[160, 160], [330, 160], [330, 330]]);
assert.deepEqual(prender({ x: 5000, y: -30 }, "g", e), { x: 1590, y: 0 }, "a tela encolheu"); assert.deepEqual(prender({ x: 50, y: 50 }, "g", { largura: 200, altura: 200 }), { x: 0, y: 0 }, "não cabe: fica no canto");
assert.deepEqual(encostar({ x: 274, y: 104 }, "p", [w(100, 100)], e), { x: 270, y: 100 }, "encosta no vizinho e alinha"); assert.deepEqual(encostar({ x: 600, y: 700 }, "p", [w(100, 100)], e), { x: 600, y: 700 }, "longe, fica onde foi solto");
assert.deepEqual(encostar({ x: 25, y: 14 }, "p", [], e), { x: 20, y: 20 }, "beirada"); assert.equal(encostar({ x: 104, y: 700 }, "p", [w(100, 100)], e).x, 104, "o do outro canto não puxa");
const postos = []; for (let i = 0; i < 40; i++) { const tam = "pmg"[i % 3], l = vaga(tam, postos, e); assert.ok(dentro(l, tam), `${i}`); if (l.x !== Math.round(e.largura / 2 - medida(tam)[0] / 2)) { const [a, b] = medida(tam); assert.ok(!postos.some((o) => { const [c, d] = medida(o.tam); return l.x < o.x + c && l.x + a > o.x && l.y < o.y + d && l.y + b > o.y; }), `${i} caiu em cima de outro`); postos.push({ ...w(l.x, l.y, tam), id: `${i}` }); } }
assert.ok(postos.length > 14, `couberam ${postos.length}`);
console.log(`widgets: tudo certo, ${postos.length} couberam sem se tocar`);
