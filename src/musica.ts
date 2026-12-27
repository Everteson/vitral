// A música que está tocando, para quem precisar mostrar: a ilha e o dashboard.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { esperar } from "./cartoes";
import { agora, ouvir, tocar, type Musica } from "./ponte";

export function usarMusica(aoReceber?: (m: Musica) => void) {
  const musica = ref<Musica>(), capa = ref<string | null>(null), posicao = ref(0);
  let base = 0, desde = 0;
  const temMusica = computed(() => !!musica.value?.titulo);
  const progresso = computed(() => (musica.value?.duracao ? posicao.value / musica.value.duracao : 0));

  // O Windows só informa a posição de vez em quando; entre uma e outra, o tempo é contado aqui.
  function passar() { const m = musica.value; if (m) posicao.value = Math.min(m.duracao, base + (m.tocando ? performance.now() - desde : 0)); }
  function receber(m: Musica) { musica.value = m; base = m.posicao; desde = performance.now(); passar(); aoReceber?.(m); }
  function mover(f: number) {
    if (!musica.value) return;
    base = f * musica.value.duracao; desde = performance.now();
    passar(); void tocar("mover", Math.round(base));
  }

  const bate = window.setInterval(passar, 1000);
  onBeforeUnmount(() => clearInterval(bate));
  const primeira = esperar(agora());
  onMounted(async () => {
    ouvir("musica", receber);
    ouvir("capa", (c) => (capa.value = c));
    const [m, c] = await primeira;
    capa.value = c; receber(m);
  });
  return { musica, capa, posicao, progresso, temMusica, mover };
}
