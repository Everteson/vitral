// A pasta inteira num bloco só, montado em `src-tauri/src/acervo/pasta.rs`. Os números são lidos direto dele, e o nome só vira texto quando
// aparece na tela: por isso 100 mil arquivos abrem como se fossem cem.
const letras = new TextDecoder();

export class Pasta {
  readonly n: number; readonly pastas: number; /** Dentro de um compactado: dá para ver e tirar, não para mexer. */ readonly leitura: boolean; /** É o resultado de uma busca, e os nomes vêm com a pasta na frente. */ readonly achados: boolean; readonly procurando: boolean; readonly lixeira: boolean;
  readonly data: Float64Array; readonly tam: Float64Array; readonly atr: Uint32Array;
  private readonly fim: Uint32Array; private readonly nomes: Uint8Array;
  constructor(b: ArrayBuffer) {
    const [n, pastas, bytes, marcas] = new Uint32Array(b, 0, 4);
    this.n = n; this.pastas = pastas; this.leitura = !!(marcas & 1); this.achados = !!(marcas & 2); this.procurando = !!(marcas & 4); this.lixeira = !!(marcas & 8);
    this.data = new Float64Array(b, 16, n); this.tam = new Float64Array(b, 16 + n * 8, n);
    this.atr = new Uint32Array(b, 16 + n * 16, n); this.fim = new Uint32Array(b, 16 + n * 20, n);
    this.nomes = new Uint8Array(b, 16 + n * 24, bytes);
  }
  nome(i: number) { return letras.decode(this.nomes.subarray(i ? this.fim[i - 1] : 0, this.fim[i])); }
  ePasta(i: number) { return (this.atr[i] & 0x10) !== 0; }
  oculto(i: number) { return (this.atr[i] & 0x2) !== 0; }
  /** Só existe na nuvem: ler o conteúdo faria o PC baixar. */
  naNuvem(i: number) { return (this.atr[i] & 0x441000) !== 0; }
  /** Pasta com ícone próprio, como Downloads, vem marcada assim. */
  enfeitada(i: number) { return (this.atr[i] & 0x5) !== 0; }
  /** Onde estão estes nomes agora. */
  achar(nomes: Set<string>) { const r = new Set<number>(); if (nomes.size) for (let i = 0; i < this.n && r.size < nomes.size; i++) if (nomes.has(this.nome(i))) r.add(i); return r; }
}

/** "2024\\foto.jpg" vira a pasta e o nome. Fora de uma busca a pasta é vazia. Na Lixeira, o que vem depois do zero é onde o arquivo está agora. */
export const partir = (inteiro: string) => { const t = inteiro.split("\0", 1)[0], c = t.lastIndexOf("\\"); return c < 0 ? ["", t] : [t.slice(0, c), t.slice(c + 1)]; };
/** ".pdf", em minúsculas. Vazio para quem não tem. */
export const finalDe = (caminho: string) => { const nome = partir(caminho)[1], p = nome.lastIndexOf("."); return p > 0 ? nome.slice(p).toLowerCase() : ""; };
/** ZIP, RAR e 7z abrem aqui como se fossem pasta. */
export const eCaixa = (nome: string) => /[^\\]\.(zip|rar|7z|cbz|cbr|cb7)(\.001)?$/i.test(nome);
/** Sem pasta, o nome já é o caminho: é o resultado de uma busca no PC inteiro. */
export const juntar = (pasta: string, nome: string) => (!pasta ? nome : pasta.endsWith("\\") ? pasta + nome : `${pasta}\\${nome}`);
/** Sem acento e em minúsculas, para o filtro achar "ação" com "acao". */
export const simples = (t: string) => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

const unidades = ["bytes", "KB", "MB", "GB", "TB"], numero = [0, 1, 2].map((c) => new Intl.NumberFormat("pt-BR", { maximumFractionDigits: c }));
export const inteiro = (n: number) => numero[0].format(n);
export function tamanho(b: number) {
  let u = 0;
  while (b >= 1000 && u < 4) { b /= 1024; u++; }
  return `${numero[u && b < 10 ? 2 : u && b < 100 ? 1 : 0].format(b)} ${u || b !== 1 ? unidades[u] : "byte"}`;
}
const hora = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit" }), dia = new Intl.DateTimeFormat("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric" });
export function quando(ms: number, agora = new Date()) {
  // O Windows usa 1601 para "não sei".
  if (ms < 0) return "";
  const d = new Date(ms), hoje = new Date(agora.getFullYear(), agora.getMonth(), agora.getDate()).getTime();
  if (ms >= hoje && ms < hoje + 864e5) return `Hoje, ${hora.format(d)}`;
  if (ms >= hoje - 864e5 && ms < hoje) return `Ontem, ${hora.format(d)}`;
  return `${dia.format(d)} ${hora.format(d)}`;
}

/** Cada um tem o seu desenho, então o tipo não basta. */
const proprios = new Set([".exe", ".lnk", ".ico", ".url", ".cur", ".ani", ".scr", ".msc", ".appref-ms"]);
export function icone(p: Pasta, i: number, nome: string, pasta: string) {
  if (p.ePasta(i)) return p.enfeitada(i) ? `exe:${juntar(pasta, nome)}` : "tipo:pasta";
  const f = finalDe(nome);
  return proprios.has(f) && !p.naNuvem(i) && !p.leitura ? `exe:${juntar(pasta, nome)}` : `tipo:${f}`;
}
const comMiniatura = new Set([".jpg", ".jpeg", ".jfif", ".png", ".gif", ".webp", ".bmp", ".tif", ".tiff", ".heic", ".avif", ".svg", ".psd", ".pdf", ".mp4", ".mkv", ".mov", ".avi", ".webm", ".wmv", ".m4v", ".mp3", ".flac", ".m4a", ".stl", ".3mf"]);
export const temMiniatura = (p: Pasta, i: number, nome: string) => !p.ePasta(i) && !p.naNuvem(i) && !p.leitura && comMiniatura.has(finalDe(nome));
