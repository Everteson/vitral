<script lang="ts">
// As miniaturas prontas valem para a janela toda. São pedidas poucas por vez, e quem acabou de aparecer passa na frente.
import { acervoMiniatura } from "../ponte";
const prontas = new Map<string, ImageBitmap | null>(), fila: { chave: string; caminho: string; lado: number; fim: () => void }[] = [];
const JUNTAS = 4, MAXIMO = 500;
let indo = 0;
function andar() {
  while (indo < JUNTAS && fila.length) {
    const p = fila.pop()!;
    indo++;
    void acervoMiniatura(p.caminho, p.lado)
      .then((b) => { const [l, a] = new Uint16Array(b, 0, 2); return createImageBitmap(new ImageData(new Uint8ClampedArray(b, 4), l, a)); })
      .catch(() => null)
      .then((i) => {
        if (prontas.size >= MAXIMO) { const velha = prontas.keys().next().value!; prontas.delete(velha); }
        prontas.set(p.chave, i); indo--; p.fim(); andar();
      });
  }
}
</script>
<script setup lang="ts">
// Foto, vídeo ou PDF em miniatura. Enquanto ela não vem, ou se não tiver, fica o ícone.
import { onBeforeUnmount, ref, shallowRef, watch } from "vue";
import IconeApp from "../IconeApp.vue";

const props = defineProps<{ caminho: string; /** Muda quando o arquivo muda. */ marca: number; icone: string; lado: number }>();
const tela = ref<HTMLCanvasElement>(), imagem = shallowRef<ImageBitmap | null>(null);
let espera: (typeof fila)[number] | undefined;
const largar = () => { const i = espera ? fila.indexOf(espera) : -1; if (i >= 0) fila.splice(i, 1); espera = undefined; };
// A que já estava pronta chega antes de a tela existir, por isso espera as duas.
watch([imagem, tela], ([i, t]) => { if (!i || !t) return; t.width = i.width; t.height = i.height; t.getContext("2d")!.drawImage(i, 0, 0); }, { flush: "post" });
watch(() => [props.caminho, props.marca, props.lado] as const, ([caminho, marca, l]) => {
  largar();
  const lado = Math.round(l * devicePixelRatio), chave = `${lado}|${marca}|${caminho}`;
  if (prontas.has(chave)) { const i = prontas.get(chave)!; prontas.delete(chave); prontas.set(chave, i); imagem.value = i; return; }
  imagem.value = null;
  espera = { chave, caminho, lado, fim: () => { espera = undefined; if (props.caminho === caminho && props.marca === marca) imagem.value = prontas.get(chave) ?? null; } };
  fila.push(espera); andar();
}, { immediate: true, flush: "post" });
onBeforeUnmount(largar);
</script>

<template>
  <span class="miniatura-arquivo" :style="{ width: `${lado}px`, height: `${lado}px` }"><canvas v-show="imagem" ref="tela" /><IconeApp v-if="!imagem" :id="icone" :tamanho="lado > 120 ? 72 : Math.min(48, lado)" /></span>
</template>

<style>
.miniatura-arquivo { display: grid; flex: none; place-items: center }
.miniatura-arquivo canvas { max-width: 100%; max-height: 100%; border-radius: calc(var(--raio-campo) / 2); box-shadow: 0 1px 5px #00000059 }
</style>
