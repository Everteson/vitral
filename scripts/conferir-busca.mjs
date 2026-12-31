// `npm run busca`: confere as contas, as medidas, as moedas e as ordens da busca do Iniciar.
import assert from "node:assert/strict";
import { calcular, duracao, fazer, lerMoeda, numero } from "../src/iniciar/fazer.ts";
const mundo = { cotacao: { dia: "2026-12-30", vale: { EUR: 1, BRL: 6, USD: 1.2, GBP: 0.8 } }, temas: [{ id: "neon", nome: "Neon da chuva" }, { id: "vidro", nome: "Vidro" }], secoes: [{ id: "dock", nome: "Dock" }, { id: "mural", nome: "Mural" }] };
const um = (t) => { const r = fazer(t, mundo); return r.certas[0] ?? r.outras[0]; };
for (const [t, v] of [["1.234,5", 1234.5], ["1,234.5", 1234.5], ["1.500", 1500], ["1.5", 1.5], ["0.125", 0.125], ["2,75", 2.75], ["abc", NaN]]) assert.equal(numero(t), v, t);
for (const [t, v] of [["2+3*4", 14], ["(2+3)*4", 20], ["12% de 350", 42], ["350 + 12%", 392], ["350 - 10%", 315], ["2^10", 1024], ["2^3^2", 512], ["-3^2", -9], ["raiz de 144", 12], ["1.500,50 * 2", 3001], ["10/4", 2.5], ["0,1+0,2", 0.3], ["3 x 4", 12], ["200*15%", 30], ["7=", null], ["1/0", null], ["2+", null], ["(2+3", null], ["steam", null], ["42", null], ["c++", null], ["a+b", null], ["2024-", null], ["(".repeat(300) + "1", null]]) assert.equal(calcular(t), v, t);
for (const [t, v] of [["1h", 60], ["1h30", 90], ["90 min", 90], ["2 horas", 120], ["1 hora e meia", 90], ["meia hora", 30], ["uma hora", 60], ["1 h e 15 min", 75], ["30", null], ["99h", null], ["amanha", null]]) assert.equal(duracao(t), v, t);
assert.deepEqual(lerMoeda("50 dólares em reais"), { n: 50, de: "USD", para: "BRL" }); assert.deepEqual(lerMoeda("US$ 50"), { n: 50, de: "USD", para: "BRL" }); assert.deepEqual(lerMoeda("R$ 1.500,00"), { n: 1500, de: "BRL", para: "USD" }); assert.equal(lerMoeda("50 gatos em reais"), null); assert.equal(lerMoeda("50"), null);
const limpo = (t) => um(t)?.nome.replace(/\u00a0/g, " ");
for (const [t, nome] of [["50 dolares em reais", "R$ 250,00"], ["10 km em milhas", "6,2137 milhas"], ["72 f em c", "22,2222 °C"], ["5 gb em mb", "5.120 MB"], ["1,80 m em pés", "5,9055 pés"], ["10 libras em kg", "4,5359 kg"], ["10 libras em reais", "R$ 75,00"], ["12% de 350", "42"], ["desligar em 1h", "Desligar daqui a 1 h"], ["suspender daqui a 90 min", "Suspender daqui a 1 h e 30 min"], ["cancelar desligamento", "Cancelar o desligamento"], ["volume 30", "Volume em 30%"], ["brilho 50%", "Brilho em 50%"], ["tema neon", "Tema Neon da chuva"], ["desligar", "Desligar o PC"], ["não perturbe", "Ligar o não perturbe"], ["desligar luz noturna", "Desligar a luz noturna"], ["manter acordado 2h", "Manter acordado por 2 h"], ["dock", "Vitral: Dock"], ["mixer", "Mixer"]]) assert.equal(limpo(t), nome, t);
// O que fecha tudo só aparece com a palavra inteira, depois dos apps, e pede de novo.
for (const t of ["des", "deslig", "reinicia", "volume 300", "tema xyz", "chrome", "50 dolares em km"]) assert.equal(um(t), undefined, t);
assert.ok(um("desligar").confirma && !fazer("desligar", mundo).certas.length && um("reiniciar").confirma && !um("bloquear").confirma);
assert.equal(um("1.000 * 1,5").copia, "1500");
console.log("busca: tudo certo");
