<script setup lang="ts">
// A capa do disco. No tema pixel ela é redesenhada em poucos pontos e poucas cores.
import { onMounted, ref, watch } from "vue";
import { tema } from "./temas";

const props = defineProps<{ src: string; pontos: number }>();
const tela = ref<HTMLCanvasElement>();
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const CORES = 5;

async function pintar() {
  const c = tela.value;
  if (!c) return;
  const img = new Image();
  img.src = props.src;
  try { await img.decode(); } catch { return; }
  // A faixa pode ter trocado enquanto a imagem abria.
  if (img.src !== props.src || c !== tela.value) return;
  const n = (c.width = c.height = props.pontos);
  const g = c.getContext("2d", { willReadFrequently: true })!;
  const lado = Math.min(img.width, img.height);
  g.imageSmoothingQuality = "high";
  g.drawImage(img, (img.width - lado) / 2, (img.height - lado) / 2, lado, lado, 0, 0, n, n);
  const d = g.getImageData(0, 0, n, n);
  const passo = 255 / (CORES - 1);
  for (let i = 0; i < n * n; i++) {
    const ajuste = (BAYER[((i / n) | 0) % 4 * 4 + (i % n) % 4] / 16 - 0.47) * passo * 0.55;
    for (let k = 0; k < 3; k++) d.data[i * 4 + k] = Math.round((d.data[i * 4 + k] + ajuste) / passo) * passo;
  }
  g.putImageData(d, 0, 0);
}
onMounted(pintar);
watch(() => [props.src, tema.value], pintar, { flush: "post" });
</script>

<template>
  <canvas v-if="tema.capaPixel" ref="tela" class="arte" />
  <img v-else class="arte" :src="src" alt="" />
</template>

<style>
.arte { display: block; object-fit: cover }
canvas.arte { image-rendering: pixelated }
</style>
