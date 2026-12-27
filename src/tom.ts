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

const prontos = new Map<string, string>();
async function tingir(src: string, escura: Cor, clara: Cor) {
  const chave = `${escura}|${clara}|${src}`, feito = prontos.get(chave);
  if (feito) return feito;
  const img = new Image(); img.src = src; await img.decode();
  const tela = document.createElement("canvas"); tela.width = img.naturalWidth; tela.height = img.naturalHeight;
  const c = tela.getContext("2d", { willReadFrequently: true })!; c.drawImage(img, 0, 0);
  const d = c.getImageData(0, 0, tela.width, tela.height); pintar(d.data, escura, clara); c.putImageData(d, 0, 0);
  // Tem app que troca de ícone o dia todo; a lista não pode crescer para sempre.
  if (prontos.size > 500) prontos.clear();
  const r = tela.toDataURL(); prontos.set(chave, r);
  return r;
}

const cores = computed<[Cor, Cor] | null>(() => { void tema.value; return config.value.icones === "tema" ? [cor("--icone-escuro"), cor("--icone-claro")] : null; });
/** O endereço da imagem para mostrar, que acompanha o tema e a escolha da pessoa. */
export function comTom(src: () => string | null | undefined): Ref<string> {
  const r = ref("");
  watch([src, cores], async ([s, c]) => { if (!s || !c) { r.value = s ?? ""; return; } const t = await tingir(s, ...c).catch(() => s); if (s === src() && c === cores.value) r.value = t; }, { immediate: true, flush: "post" });
  return r;
}
