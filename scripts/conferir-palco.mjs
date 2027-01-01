// `npm run palco`: confere a navegação pelo controle e a ordem do que aparece.
import assert from "node:assert/strict";
import { vizinho } from "../src/palco/andar.ts";
import { continuar, linhaDeMedidas, procurar, quando, tempo } from "../src/palco/itens.ts";
// Uma fileira de três em cima e duas embaixo, a segunda desalinhada.
const q = [[0, 0], [110, 0], [220, 0], [0, 110], [150, 110]].map(([x, y]) => ({ x, y, w: 100, h: 100 }));
const vai = (de, d) => { const o = q.filter((_, i) => i !== de), i = vizinho(q[de], o, d); return i < 0 ? -1 : q.indexOf(o[i]); };
for (const [de, d, para] of [[0, "direita", 1], [1, "direita", 2], [2, "direita", -1], [2, "esquerda", 1], [0, "baixo", 3], [1, "baixo", 4], [2, "baixo", 4], [4, "cima", 1], [3, "direita", 4], [0, "cima", -1], [3, "esquerda", -1]]) assert.equal(vai(de, d), para, `${de} ${d}`);
// Uma barra larga em cima de dois botões: descer cai no de baixo, e não pula a linha.
const p = [{ x: 0, y: 0, w: 210, h: 40 }, { x: 0, y: 50, w: 100, h: 50 }, { x: 110, y: 50, w: 100, h: 50 }, { x: 0, y: 110, w: 210, h: 40 }];
assert.ok([0, 1].includes(vizinho(p[0], p.slice(1), "baixo"))); assert.equal(vizinho(p[3], p.slice(0, 3), "cima") > 0, true);
const agora = new Date(2027, 0, 10, 15).getTime() / 1000, h = 3600;
for (const [s, t] of [[agora - h, "Hoje"], [agora - 15 * h - 60, "Ontem"], [agora - 39 * h - 60, "Há 2 dias"], [0, ""], [null, ""]]) assert.equal(quando(s, agora), t);
assert.deepEqual([tempo(45), tempo(60), tempo(393), tempo(2520), tempo(null)], ["45 min", "1 h", "6 h 33 min", "42 h", ""]);
const j = (id, ultima) => ({ id, nome: id, loja: "Steam", icone: "", ultima }), a = [{ id: "x", nome: "X" }, { id: "y", nome: "Y" }];
assert.deepEqual(continuar([j("velho", 10), j("nunca", null)], a, { x: 50 }).map((i) => i.id), ["x", "velho", "nunca"]);
const nomes = ["Resident Evil 7", "League of Legends", "Evil West", "Notepad"].map((nome) => ({ id: nome, nome, sobre: "", icone: "" }));
assert.deepEqual(procurar(nomes, "evil").map((i) => i.nome), ["Evil West", "Resident Evil 7"]); assert.deepEqual(procurar(nomes, " "), []);
const med = linhaDeMedidas({ fps: 86.6, falta: null, placa: 0.674, grausPlaca: 61, processador: 0.3, grausProcessador: null });
assert.deepEqual(med, [["FPS", "87"], ["Placa", "67% 61°"], ["Processador", "30%"]]);
console.log("palco: tudo certo");
