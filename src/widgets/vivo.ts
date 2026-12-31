// Um widget coberto por outra janela não trabalha: nem relógio, nem leitura, nem animação.
import { onBeforeUnmount, ref, watch } from "vue";

export const vivo = ref(true);
/** Chama já, e de novo a cada `ms`, enquanto dá para ver. */
export function bater(fazer: () => unknown, ms: number) {
  let relogio = 0;
  const parar = watch(vivo, (v) => { clearInterval(relogio); if (v) { void fazer(); relogio = window.setInterval(fazer, ms); } }, { immediate: true });
  onBeforeUnmount(() => { parar(); clearInterval(relogio); });
}
/** A hora, que só muda na virada do minuto. */
export function usarMinuto() {
  const agora = ref(new Date()); let espera = 0;
  const passar = () => { agora.value = new Date(); clearTimeout(espera); if (vivo.value) espera = window.setTimeout(passar, 60_050 - (Date.now() % 60_000)); };
  const parar = watch(vivo, passar, { immediate: true });
  onBeforeUnmount(() => { parar(); clearTimeout(espera); });
  return agora;
}
