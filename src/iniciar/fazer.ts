// O que a busca responde e faz sozinha: contas, medidas, moedas e ordens para o PC. Sem nada da tela, para dar para testar sozinho.
import { limpar } from "./busca.ts";

/** Uma ordem que a tela sabe cumprir. */
export type Ordem =
  | { faz: "energia"; valor: "bloquear" | "suspender" | "reiniciar" | "desligar" }
  | { faz: "plano"; qual: "desligar" | "suspender" | "acordado"; valor: string }
  | { faz: "volume" | "brilho"; valor: number }
  | { faz: "mudo" | "luz" | "silencio" | "microfone"; valor: boolean }
  | { faz: "tema"; valor: string }
  | { faz: "config"; valor: string }
  | { faz: "painel"; valor: "agenda" | "rapido" | "dash" | "avisos" | "notas" | "mixer" | "energia" }
  | { faz: "pulso" | "acervo" };
export interface Pronto { chave: string; nome: string; sobre: string; icone: "calculadora" | "energia" | "sol" | "volume" | "mudo" | "lua" | "silencio" | "mic" | "aparencia" | "engrenagem" | "painel" | "pulso" | "pasta" | "sair" | "reiniciar" | "cadeado" | "relogio"; /** O que vai para a área de transferência. */ copia?: string; ordem?: Ordem; /** Fecha o que está aberto: pede uma segunda vez. */ confirma?: boolean }

// ---------- números ----------
/** "1.234,5", "1234.5" e "1,234.5" são o mesmo número. */
export function numero(t: string): number {
  const s = t.trim(), v = s.lastIndexOf(","), p = s.lastIndexOf(".");
  if (!/^\d[\d.,]*$|^[.,]\d+$/.test(s)) return NaN;
  if (v >= 0 && p >= 0) return Number(v > p ? s.replaceAll(".", "").replace(",", ".") : s.replaceAll(",", ""));
  // Só pontos em grupos de três é milhar, como se escreve aqui: 1.500 é mil e quinhentos.
  if (/^[1-9]\d{0,2}(\.\d{3})+$/.test(s)) return Number(s.replaceAll(".", ""));
  return Number(s.replace(",", "."));
}
export const escrever = (n: number, casas = 6) => new Intl.NumberFormat("pt-BR", { maximumFractionDigits: Math.abs(n) >= 1000 ? Math.min(casas, 2) : casas, maximumSignificantDigits: Math.abs(n) < 1 && n !== 0 ? 6 : undefined }).format(Math.abs(n) < 1e-12 ? 0 : n);

// ---------- contas ----------
/** Lê a conta letra por letra. Nada aqui roda como código. */
export function calcular(texto: string): number | null {
  const t = limpar(texto).replace(/\s*=\s*$/, "").replaceAll("×", "*").replaceAll("÷", "/").replaceAll("−", "-").replace(/(\d)\s*x\s*(?=[\d(])/g, "$1*").replace(/\braiz(?: quadrada)?(?: de)?\b/g, "√").replace(/%\s*(?:de|do|da)\s+/g, "%*");
  const partes = t.match(/\d[\d.,]*|[.,]\d+|[-+*/^()%√]|\S/g) ?? [];
  if (!partes.length || !partes.some((p) => /[-+*/^%√]/.test(p)) || partes.length > 200) return null;
  let i = 0, fundo = 0;
  const erro = () => { throw new Error(); };
  const atomo = (): number => {
    const p = partes[i++];
    if (p === "(") { if (++fundo > 40) erro(); const v = soma(); if (partes[i++] !== ")") erro(); fundo--; return v; }
    if (p === "√") { if (++fundo > 40) erro(); const v = Math.sqrt(atomo()); fundo--; return v; }
    const n = p === undefined ? NaN : numero(p);
    return Number.isNaN(n) ? erro() as never : n;
  };
  const potencia = (): number => { const b = atomo(); if (partes[i] !== "^") return b; i++; if (++fundo > 40) erro(); const v = b ** sinal(); fundo--; return v; };
  const sinal = (): number => { let s = 1; while (partes[i] === "-" || partes[i] === "+") if (partes[i++] === "-") s = -s; return s * potencia(); };
  /** `porcento` é quando a parte toda é uma porcentagem: 350 + 12% soma 12% de 350. */
  const parte = (): { v: number; porcento: boolean } => {
    let v = sinal(), porcento = false;
    if (partes[i] === "%") { i++; v /= 100; porcento = true; }
    while (partes[i] === "*" || partes[i] === "/") { const vezes = partes[i++] === "*"; let d = sinal(); if (partes[i] === "%") { i++; d /= 100; } v = vezes ? v * d : v / d; porcento = false; }
    return { v, porcento };
  };
  const soma = (): number => { let v = parte().v; while (partes[i] === "+" || partes[i] === "-") { const mais = partes[i++] === "+", d = parte(), q = d.porcento ? v * d.v : d.v; v = mais ? v + q : v - q; } return v; };
  try { const v = soma(); return i === partes.length && Number.isFinite(v) ? Number(v.toPrecision(14)) : null; } catch { return null; }
}

// ---------- medidas ----------
/** Cada grupo tem uma medida que vale 1. Os nomes já vêm sem acento. */
const medidas: { nome: string; vale: number; de: string[] }[][] = [
  [["mm", 0.001, "milimetro milimetros"], ["cm", 0.01, "centimetro centimetros"], ["m", 1, "metro metros"], ["km", 1000, "quilometro quilometros"], ["pol", 0.0254, "polegada polegadas in inch"], ["pés", 0.3048, "pe pes ft"], ["jardas", 0.9144, "jarda jardas yd"], ["milhas", 1609.344, "milha milhas mi"], ["milhas náuticas", 1852, "nm"]],
  [["mg", 1e-6, "miligrama miligramas"], ["g", 0.001, "grama gramas"], ["kg", 1, "quilo quilos quilograma quilogramas"], ["t", 1000, "tonelada toneladas"], ["lb", 0.45359237, "libra libras lbs"], ["oz", 0.028349523125, "onca oncas"]],
  [["ml", 0.001, "mililitro mililitros"], ["L", 1, "l litro litros"], ["galões", 3.785411784, "galao galoes gal"]],
  [["B", 1, "b byte bytes"], ["KB", 1024, "kb"], ["MB", 1024 ** 2, "mb mega megas"], ["GB", 1024 ** 3, "gb giga gigas"], ["TB", 1024 ** 4, "tb tera teras"]],
  [["km/h", 1, "km/h kmh kph"], ["m/s", 3.6, "m/s"], ["mph", 1.609344, "mph"], ["nós", 1.852, "no nos"]],
  [["s", 1, "s segundo segundos seg"], ["min", 60, "min minuto minutos"], ["h", 3600, "h hora horas"], ["dias", 86400, "dia dias"], ["semanas", 604800, "semana semanas"]],
].map((g) => (g as [string, number, string][]).map(([nome, vale, de]) => ({ nome, vale, de: [limpar(nome), ...de.split(" ")] })));
const graus: Record<string, string[]> = { "°C": ["c", "°c", "celsius", "graus celsius"], "°F": ["f", "°f", "fahrenheit", "graus fahrenheit"], K: ["k", "kelvin"] };
function converter(n: number, de: string, para: string): [number, string] | null {
  for (const g of medidas) { const a = g.find((m) => m.de.includes(de)), b = g.find((m) => m.de.includes(para)); if (a && b && a !== b) return [(n * a.vale) / b.vale, b.nome]; }
  const qual = (t: string) => Object.keys(graus).find((k) => graus[k].includes(t)), a = qual(de), b = qual(para);
  if (!a || !b || a === b) return null;
  const c = a === "°C" ? n : a === "°F" ? ((n - 32) * 5) / 9 : n - 273.15;
  return [b === "°C" ? c : b === "°F" ? (c * 9) / 5 + 32 : c + 273.15, b];
}

// ---------- moedas ----------
/** Quanto vale um euro em cada uma, e de que dia é. */
export interface Cotacao { dia: string; vale: Record<string, number> }
const moedas: Record<string, string> = { BRL: "real reais brl r$", USD: "dolar dolares usd us$ $", EUR: "euro euros eur €", GBP: "libra libras esterlina gbp £", JPY: "iene ienes jpy ¥", ARS: "ars", CAD: "cad", AUD: "aud", CHF: "franco francos chf", CNY: "yuan yuans cny", MXN: "mxn" };
const moeda = (t: string) => Object.keys(moedas).find((k) => moedas[k].split(" ").includes(t));
/** `{ n, de, para }` quando o texto fala de dinheiro. Sem dizer para qual, é para real; e de real, para dólar. */
export function lerMoeda(texto: string): { n: number; de: string; para: string } | null {
  const t = limpar(texto), m = t.match(/^(r\$|us\$|[$€£¥])?\s*([\d.,]+)\s*(r\$|us\$|[$€£¥]|[a-z]+)?(?:\s+(?:em|para|pra|to|in)\s+([a-z$€£¥]+))?$/);
  if (!m || (m[1] && m[3])) return null;
  const n = numero(m[2]), de = moeda(m[1] ?? m[3] ?? ""), para = m[4] ? moeda(m[4]) : de === "BRL" ? "USD" : "BRL";
  return !Number.isNaN(n) && de && para && de !== para ? { n, de, para } : null;
}
const dinheiro = (n: number, m: string) => new Intl.NumberFormat("pt-BR", { style: "currency", currency: m }).format(n);

// ---------- ordens ----------
/** "1h30", "90 min", "2 horas" e "1 hora e meia", em minutos. */
export function duracao(t: string): number | null {
  const s = limpar(t).replace(/\bmeia hora\b/, "30 min").replace(/\buma?\b/g, "1").replace(/(\d)\s*h(?:oras?)?\s+e\s+meia\b/, "$1h30");
  const m = s.match(/^(?:(\d{1,2}(?:[.,]\d)?)\s*(?:h|hs|horas?))?\s*(?:e\s+)?(?:(\d{1,4})\s*(?:m|min|minutos?)?)?$/);
  if (!m || (!m[1] && !(m[2] && /m/.test(s)))) return null;
  const n = Math.round((m[1] ? numero(m[1]) * 60 : 0) + (m[2] ? Number(m[2]) : 0));
  return n >= 1 && n <= 1440 ? n : null;
}
export const emTempo = (n: number) => { const h = Math.floor(n / 60), m = n % 60; return [h && `${h} h`, m && `${m} min`].filter(Boolean).join(" e "); };

export interface Mundo { cotacao: Cotacao | null; temas: { id: string; nome: string }[]; secoes: { id: string; nome: string }[] }
const paineis: [string, "agenda" | "rapido" | "dash" | "avisos" | "notas" | "mixer" | "energia", string][] = [["agenda", "agenda", "Agenda"], ["calendario", "agenda", "Agenda"], ["painel rapido", "rapido", "Painel rápido"], ["dashboard", "dash", "Dashboard"], ["notificacoes", "avisos", "Notificações"], ["notas", "notas", "Notas"], ["mixer", "mixer", "Mixer"], ["painel de energia", "energia", "Painel de energia"]];

function ordens(t: string, m: Mundo): Pronto[] {
  const v: Pronto[] = [];
  const por = (p: Omit<Pronto, "chave">) => v.push({ chave: `faz:${p.nome}`, ...p });
  const depois = t.match(/^(desligar|suspender|dormir)(?: o pc| o computador)?\s+(?:em|daqui a|daqui)\s+(.+)$/), quanto = depois && duracao(depois[2]);
  if (quanto) { const s = depois[1] !== "desligar"; por({ nome: `${s ? "Suspender" : "Desligar"} daqui a ${emTempo(quanto)}`, sobre: "Dá para cancelar no painel de energia, ou com “cancelar desligamento”", icone: "relogio", ordem: { faz: "plano", qual: s ? "suspender" : "desligar", valor: String(quanto) } }); }
  if (/^cancelar (o )?(desligamento|desligar|suspender)$/.test(t)) por({ nome: "Cancelar o desligamento", sobre: "O PC continua ligado", icone: "relogio", ordem: { faz: "plano", qual: "desligar", valor: "nao" } });
  const acordado = t.match(/^(?:manter |ficar |deixar )?acordado(?:\s+(?:por\s+)?(.+))?$/);
  if (acordado) { const n = acordado[1] ? duracao(acordado[1]) : 0; if (n !== null) por({ nome: n ? `Manter acordado por ${emTempo(n)}` : "Manter acordado", sobre: n ? "A tela e o PC não dormem nesse tempo" : "Até você desligar no painel de energia", icone: "sol", ordem: { faz: "plano", qual: "acordado", valor: n ? String(n) : "sempre" } }); }
  const e = t.match(/^(bloquear|suspender|reiniciar|desligar)(?: (?:o )?(?:pc|computador|tela))?$/);
  if (e) {
    const valor = e[1] as "bloquear" | "suspender" | "reiniciar" | "desligar", fecha = valor === "reiniciar" || valor === "desligar";
    por({ nome: `${valor[0].toUpperCase()}${valor.slice(1)} o PC`, sobre: fecha ? "Fecha tudo o que está aberto" : "Agora", icone: ({ bloquear: "cadeado", suspender: "lua", reiniciar: "reiniciar", desligar: "sair" } as const)[valor], ordem: { faz: "energia", valor }, confirma: fecha });
  }
  const nivel = t.match(/^(volume|som|brilho)\s+(?:em\s+)?(\d{1,3})\s*%?$/);
  if (nivel && Number(nivel[2]) <= 100) { const b = nivel[1] === "brilho"; por({ nome: `${b ? "Brilho" : "Volume"} em ${Number(nivel[2])}%`, sobre: b ? "Em todos os monitores que deixam" : "Na saída de som de agora", icone: b ? "sol" : "volume", ordem: { faz: b ? "brilho" : "volume", valor: Number(nivel[2]) / 100 } }); }
  if (/^(mudo|sem som|silenciar)$/.test(t)) por({ nome: "Tirar o som", sobre: "Do PC inteiro", icone: "mudo", ordem: { faz: "mudo", valor: true } });
  if (/^(com som|tirar do mudo|voltar o som)$/.test(t)) por({ nome: "Voltar o som", sobre: "Do PC inteiro", icone: "volume", ordem: { faz: "mudo", valor: false } });
  const liga = t.match(/^(ligar |ativar |desligar |desativar )?(?:o |a )?(nao perturbe|luz noturna|microfone)$/);
  if (liga) {
    const sim = !/^des/.test(liga[1] ?? ""), que = ({ "nao perturbe": ["o não perturbe", "silencio", "silencio"], "luz noturna": ["a luz noturna", "luz", "lua"], microfone: ["o microfone", "microfone", "mic"] } as const)[liga[2] as "microfone"];
    for (const s of liga[1] ? [sim] : [true, false]) por({ nome: `${s ? "Ligar" : "Desligar"} ${que[0]}`, sobre: "", icone: que[2], ordem: { faz: que[1], valor: s } });
  }
  const tema = t.match(/^tema\s+(.+)$/);
  if (tema) for (const x of m.temas.filter((x) => limpar(x.nome).split(/\s+/).some((p) => p.startsWith(tema[1])) || limpar(x.nome).startsWith(tema[1])).slice(0, 3)) por({ nome: `Tema ${x.nome}`, sobre: "Troca na hora", icone: "aparencia", ordem: { faz: "tema", valor: x.id } });
  if (t.length > 2) {
    for (const [n, valor, nome] of paineis) if (n.startsWith(t) && !v.some((p) => p.nome === nome)) por({ nome, sobre: "Abre o painel do Vitral", icone: "painel", ordem: { faz: "painel", valor } });
    if ("pulso".startsWith(t) || "gerenciador de tarefas".startsWith(t)) por({ nome: "Pulso", sobre: "O gerenciador de tarefas do Vitral", icone: "pulso", ordem: { faz: "pulso" } });
    if ("acervo".startsWith(t)) por({ nome: "Acervo", sobre: "Os arquivos, no Vitral", icone: "pasta", ordem: { faz: "acervo" } });
    for (const s of m.secoes.filter((s) => limpar(s.nome).startsWith(t.replace(/^(config|configurar|configuracoes)( do| da| de)?\s+/, ""))).slice(0, 2)) por({ nome: `Vitral: ${s.nome}`, sobre: "Nas configurações do Vitral", icone: "engrenagem", ordem: { faz: "config", valor: s.id } });
  }
  return v;
}

/** `certas` vão antes de tudo, porque o texto só podia ser isso. As outras vêm depois dos apps. */
export function fazer(texto: string, m: Mundo): { certas: Pronto[]; outras: Pronto[] } {
  const t = limpar(texto).replace(/\s+/g, " "), certas: Pronto[] = [];
  const conta = calcular(texto);
  if (conta !== null) certas.push({ chave: "conta", nome: escrever(conta, 10), sobre: "Enter copia o resultado", icone: "calculadora", copia: escrever(conta, 10).replaceAll(".", "") });
  const c = t.match(/^([\d.,]+)\s*([a-z°/ ]+?)\s+(?:em|para|pra|to|in)\s+([a-z°/ ]+)$/), n = c ? numero(c[1]) : NaN, r = c && !Number.isNaN(n) ? converter(n, c[2], c[3]) : null;
  if (r) certas.push({ chave: "medida", nome: `${escrever(r[0], 4)} ${r[1]}`, sobre: "Enter copia o resultado", icone: "calculadora", copia: escrever(r[0], 4).replaceAll(".", "") });
  const d = r ? null : lerMoeda(texto), q = m.cotacao;
  if (d && q?.vale[d.de] && q.vale[d.para]) { const v = (d.n / q.vale[d.de]) * q.vale[d.para]; certas.push({ chave: "moeda", nome: dinheiro(v, d.para), sobre: `${dinheiro(d.n, d.de)}, na cotação de ${q.dia.split("-").reverse().slice(0, 2).join("/")}. Enter copia`, icone: "calculadora", copia: new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: false }).format(v) }); }
  const o = ordens(t, m);
  // Ordem com número ou tempo dentro não se parece com nome de app nenhum.
  const certa = (p: Pronto) => !!p.ordem && (p.ordem.faz === "plano" || p.ordem.faz === "volume" || p.ordem.faz === "brilho" || p.ordem.faz === "tema");
  return { certas: [...certas, ...o.filter(certa)], outras: o.filter((p) => !certa(p)).slice(0, 4) };
}
