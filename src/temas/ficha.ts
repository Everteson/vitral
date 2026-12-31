// A ficha de um tema e a conferência dela. Sem nada da tela, para `scripts/conferir-tema.mjs` usar as mesmas regras do app.
export interface Tema {
  nome: string;
  /** Usa o vidro nativo do Windows por baixo da tela. */
  comVidro: boolean;
  /** 0 mostra o fundo nítido, 1 mostra só o borrão. */
  forca: number;
  raioFechada: number;
  raioAberta: number;
  raioPainel: number;
  icones: "liso" | "pixel";
  /** Capa em pixel art. */
  capaPixel: boolean;
  /** Altura das barras da onda em degraus; 0 é contínua. */
  degraus: number;
}
export type NomeBase = "vidro" | "pixel";
export interface Ficha extends Tema { autor: string; base: NomeBase }

export const bases: Record<NomeBase, Ficha> = {
  vidro: { nome: "Vidro", autor: "", base: "vidro", comVidro: true, forca: 0.72, raioFechada: 18, raioAberta: 24, raioPainel: 20, icones: "liso", capaPixel: false, degraus: 0 },
  pixel: { nome: "Pixel", autor: "", base: "pixel", comVidro: false, forca: 0, raioFechada: 0, raioAberta: 0, raioPainel: 0, icones: "pixel", capaPixel: true, degraus: 6 },
};

/** O vidro nas cores do papel de parede. */
export const CAMALEAO = "camaleao";
/** Os que vêm com o app. */
export const deFabrica: Record<string, Ficha> = { ...bases, [CAMALEAO]: { ...bases.vidro, nome: "Camaleão" } };

/** Limites de cada número da ficha. */
export const limites: Record<string, [number, number]> = { forca: [0, 1], raioFechada: [0, 18], raioAberta: [0, 40], raioPainel: [0, 26], degraus: [0, 12] };

/** O que faltar vem da base. Qualquer campo errado recusa o tema, com o motivo. */
export function lerFicha(texto: string): { ficha?: Ficha; erros: string[] } {
  let dados: Record<string, unknown>;
  try { dados = JSON.parse(texto); } catch (e) { return { erros: [`tema.json não é um JSON válido: ${(e as Error).message}`] }; }
  if (!dados || typeof dados !== "object" || Array.isArray(dados)) return { erros: ["tema.json precisa ser um objeto { ... }."] };
  const base = dados.base ?? "vidro";
  if (base !== "vidro" && base !== "pixel") return { erros: ['base precisa ser "vidro" ou "pixel".'] };
  const ficha = { ...bases[base], autor: "" } as Ficha & Record<string, unknown>, erros: string[] = [];
  if (typeof dados.nome !== "string" || !dados.nome.trim() || dados.nome.length > 40) erros.push("nome é obrigatório, com até 40 letras.");
  for (const [campo, valor] of Object.entries(dados)) {
    if (!(campo in ficha)) { erros.push(`${campo} não é um campo de tema.`); continue; }
    const certo = typeof ficha[campo];
    if (typeof valor !== certo) { erros.push(`${campo} precisa ser ${{ string: "um texto", number: "um número", boolean: "true ou false" }[certo as "string"]}.`); continue; }
    if (campo in limites) { const [a, b] = limites[campo]; if ((valor as number) < a || (valor as number) > b) { erros.push(`${campo} precisa ficar entre ${a} e ${b}.`); continue; } }
    if (campo === "icones" && valor !== "liso" && valor !== "pixel") { erros.push('icones precisa ser "liso" ou "pixel".'); continue; }
    (ficha as Record<string, unknown>)[campo] = valor;
  }
  return erros.length ? { erros } : { ficha, erros };
}

export const idValido = (id: string) => /^[a-z0-9][a-z0-9-]{0,39}$/.test(id) && !(id in deFabrica);
/** Só o que faria o tema não funcionar. */
export function conferirCss(id: string, css: string): string[] {
  const erros: string[] = [], limpo = css.replace(/\/\*[\s\S]*?\*\//g, "");
  if (!idValido(id)) erros.push("o nome da pasta só aceita letras minúsculas sem acento, números e hífen, e não pode ser vidro, pixel nem camaleao.");
  if (limpo.trim() && !new RegExp(`\\[data-tema=["']?${id}["']?\\]`).test(limpo)) erros.push(`tema.css não tem nenhuma regra com [data-tema="${id}"].`);
  if (/@import/i.test(limpo)) erros.push("tema.css não pode usar @import.");
  if (/url\(\s*["']?\s*(?:https?:|\/\/|file:)/i.test(limpo)) erros.push("tema.css não pode buscar nada de fora. Fonte e imagem vão dentro dele, em url(data:...).");
  const abre = limpo.split("{").length, fecha = limpo.split("}").length;
  if (abre !== fecha) erros.push(`tema.css tem ${abre - 1} "{" e ${fecha - 1} "}".`);
  return erros;
}
