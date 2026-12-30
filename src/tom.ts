// Ícones dos apps nas cores do tema: o claro e o escuro de cada ícone viram duas cores do tema, e a transparência fica.
// A medida é de cada ícone, senão um desenho todo escuro sumiria.
import { computed, ref, watch, type Ref } from "vue";
import { config } from "./config";
import { tema } from "./temas";

type Cor = [number, number, number];
function cor(variavel: string): Cor {
  const e = document.createElement("i"); e.style.color = `var(${variavel})`; document.body.append(e);
  const v = getComputedStyle(e).color.match(/[\d.]+/g)?.slice(0, 3).map(Number) ?? [255, 255, 255]; e.remove();
  return v as Cor;
}
/** Pinta os pontos no lugar. Separado da tela para dar para testar. */
export function pintar(px: Uint8ClampedArray, escura: Cor, clara: Cor) {
  const brilho = (i: number) => (px[i] * 0.3 + px[i + 1] * 0.59 + px[i + 2] * 0.11) / 255, v: number[] = [];
  for (let i = 0; i < px.length; i += 4) if (px[i + 3] > 96) v.push(brilho(i));
  if (!v.length) return;
  v.sort((a, b) => a - b);
  // Ícone de uma cor só não tem claro e escuro: ele fica todo na cor clara.
  const alto = v[Math.floor((v.length - 1) * 0.96)], faixa = Math.max(0.35, alto - v[Math.floor((v.length - 1) * 0.04)]);
  for (let i = 0; i < px.length; i += 4) {
    if (!px[i + 3]) continue;
    const t = Math.min(1, Math.max(0, (brilho(i) - alto + faixa) / faixa));
    for (let c = 0; c < 3; c++) px[i + c] = escura[c] + (clara[c] - escura[c]) * t;
  }
}

/** Pixel art: poucas cores, e cada ponto existe ou não existe. */
export function pixelar(px: Uint8ClampedArray) {
  const PASSO = 255 / 5;
  for (let i = 0; i < px.length; i += 4) {
    if (px[i + 3] < 110) { px[i + 3] = 0; continue; }
    px[i + 3] = 255;
    // Encolher apaga um pouco a cor; aqui ela volta.
    const cinza = px[i] * 0.3 + px[i + 1] * 0.59 + px[i + 2] * 0.11;
    for (let c = 0; c < 3; c++) px[i + c] = Math.round(Math.min(255, Math.max(0, cinza + (px[i + c] - cinza) * 1.2)) / PASSO) * PASSO;
  }
}

const prontos = new Map<string, string>();
async function tingir(src: string, tom: [Cor, Cor] | null, pontos: number) {
  const chave = `${tom}|${pontos}|${src}`, feito = prontos.get(chave);
  if (feito) return feito;
  const img = new Image(); img.src = src; await img.decode();
  const tela = document.createElement("canvas"); tela.width = pontos || img.naturalWidth; tela.height = pontos || img.naturalHeight;
  const c = tela.getContext("2d", { willReadFrequently: true })!; c.imageSmoothingQuality = "high"; c.drawImage(img, 0, 0, tela.width, tela.height);
  const d = c.getImageData(0, 0, tela.width, tela.height); if (tom) pintar(d.data, ...tom); if (pontos) pixelar(d.data); c.putImageData(d, 0, 0);
  // Tem app que troca de ícone o dia todo; a lista não pode crescer para sempre.
  if (prontos.size > 500) prontos.clear();
  const r = tela.toDataURL(); prontos.set(chave, r);
  return r;
}

const cores = computed<[Cor, Cor] | null>(() => { void tema.value; return config.value.icones === "tema" ? [cor("--icone-escuro"), cor("--icone-claro")] : null; });
/** Os ícones estão em pixel art agora? */
export const emPontos = computed(() => config.value.icones !== "originais" && tema.value.icones === "pixel");
/** Cada ponto ocupa dois da tela. No ícone pequeno, um só, senão não dá para reconhecer. */
const pontosPara = (tamanho: number) => (tamanho >= 24 ? Math.round(tamanho / 2) : tamanho);
/** O endereço da imagem para mostrar, que acompanha o tema e a escolha da pessoa. */
export function comTom(src: () => string | null | undefined, tamanho: () => number): Ref<string> {
  const r = ref("");
  watch([src, cores, () => (emPontos.value ? pontosPara(tamanho()) : 0)], async ([s, c, n], _, limpa) => {
    // O que a pessoa escolheu aparece como veio.
    if (!s || (!c && !n) || s.includes(";proprio")) { r.value = s ?? ""; return; }
    let velho = false; limpa(() => (velho = true));
    const t = await tingir(s, c, n).catch(() => s);
    if (!velho) r.value = t;
  }, { immediate: true, flush: "post" });
  return r;
}
