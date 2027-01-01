// Mantém uma peça de vidro nativo atrás de cada `.placa[data-cartao]` da janela.
import { nextTick, onBeforeUnmount, onMounted, watch, watchEffect, type Ref } from "vue";
import { config } from "./config";
import { fecharJanela, mostrarJanela, moverVidro, ouvir, type Cartao } from "./ponte";
import { tema } from "./temas";

export const estiloDe = (c: Cartao) => ({ left: `${c.x}px`, top: `${c.y}px`, width: `${c.w}px`, height: `${c.h}px`, borderRadius: `${c.r}px` });
/** Com a borda curva, a tinta do tema afina na beirada, para o que dobra aparecer. Só nas janelas que têm a curva. */
export const marcarLente = () => watchEffect(() => document.documentElement.toggleAttribute("data-lente", config.value.lente && tema.value.comVidro));
/** Para cartões que andam (ilha e barra de cima): leva o vidro junto com o CSS da classe `anda`. */
export function animarVidro(cartoes: Ref<Cartao[]>) {
  let primeira = true, pedido = 0;
  marcarLente();
  const levar = (ms: number) => moverVidro(cartoes.value, tema.value.forca, ms, tema.value.comVidro);
  // A borda curva ligou ou desligou: o vidro da janela foi solto e nasce de novo.
  ouvir("vidro", () => void levar(0));
  watch([cartoes, tema], () => {
    if (primeira) { primeira = false; void levar(0); return; }
    const ms = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 460;
    // Espera o CSS começar a andar, para o vidro e a tela saírem juntos.
    cancelAnimationFrame(pedido);
    pedido = requestAnimationFrame(() => void levar(ms));
  }, { immediate: true, flush: "post" });
}

const esperas: Promise<unknown>[] = [];
/** O cartão avisa que está lendo dados. O painel só aparece com eles, para não crescer na frente da pessoa. */
export function esperar<T>(leitura: Promise<T>) { esperas.push(leitura); return leitura; }

/** Para painéis: mede os cartões, mostra a janela quando está pronta e fecha com Esc. `escondido` é para quem espera ser chamado. Devolve como medir de novo. */
export function usarPainel(raiz: Ref<HTMLElement | undefined>, escondido = false) {
  let antes = "";
  marcarLente();
  const cartoes = () => [...(raiz.value?.querySelectorAll<HTMLElement>("[data-cartao]") ?? [])].concat(raiz.value?.matches("[data-cartao]") ? raiz.value : []);
  function medir() {
    const lista = cartoes().map((e) => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, r: tema.value.raioPainel }; });
    const agora = JSON.stringify([lista, tema.value]);
    if (!lista.length || agora === antes) return Promise.resolve();
    antes = agora;
    return moverVidro(lista, tema.value.forca, 0, tema.value.comVidro);
  }
  ouvir("vidro", () => { antes = ""; void medir(); });
  const olho = new ResizeObserver(() => void medir());
  const tecla = (e: KeyboardEvent) => { if (e.key === "Escape") void fecharJanela(); };
  watch(tema, () => nextTick(medir));
  onMounted(async () => {
    addEventListener("keydown", tecla);
    cartoes().forEach((c) => olho.observe(c));
    if (escondido) return void medir();
    // Leitura lenta não segura o painel: passou disso, ele abre e o dado chega depois.
    await Promise.race([Promise.allSettled(esperas), new Promise((r) => setTimeout(r, 250))]);
    await nextTick();
    await medir();
    await mostrarJanela();
  });
  onBeforeUnmount(() => { removeEventListener("keydown", tecla); olho.disconnect(); });
  return medir;
}
