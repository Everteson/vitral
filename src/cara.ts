// As cores do tema em números, para o que é desenhado fora das telas: o rolo do Alt + Tab e a janela que escorre.
import { nextTick, watch } from "vue";
import { roloCara } from "./ponte";
import { tema } from "./temas";

/** Uma conta de cores do CSS só vira número depois de pintada. */
function contar() {
  const g = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  if (!g) return;
  const e = document.body.appendChild(Object.assign(document.createElement("i"), { className: "amostra-rolo" })), c = getComputedStyle(e);
  const ler = (cor: string) => { g.clearRect(0, 0, 1, 1); g.fillStyle = cor; g.fillRect(0, 0, 1, 1); return [...g.getImageData(0, 0, 1, 1).data]; };
  void roloCara({ ligado: ler(c.color), verso: ler(c.backgroundColor), raio: Math.min(12, tema.value.raioPainel), degraus: tema.value.degraus ? 8 : 0 });
  e.remove();
}
export const mandarCara = () => watch(tema, () => void nextTick(contar), { immediate: true, flush: "post" });
