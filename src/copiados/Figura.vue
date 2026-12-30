<script setup lang="ts">
// A imagem copiada: a pequena na lista, e a inteira ao ver grande. Só vem quando chega perto de aparecer.
import { onBeforeUnmount, onMounted, ref } from "vue";
import { copiadosImagem } from "../ponte";
const props = defineProps<{ id: number; inteira?: boolean; nome: string }>();
const lugar = ref<HTMLElement>(), endereco = ref(""), falhou = ref(false);
let olho: IntersectionObserver | undefined, vivo = true;
async function ler() {
  try { const b = await copiadosImagem(props.id, !!props.inteira); if (vivo) endereco.value = URL.createObjectURL(new Blob([b], { type: "image/png" })); } catch { falhou.value = true; }
}
onMounted(() => { olho = new IntersectionObserver(([e]) => { if (e.isIntersecting) { olho?.disconnect(); void ler(); } }, { rootMargin: "300px" }); olho.observe(lugar.value!); });
onBeforeUnmount(() => { vivo = false; olho?.disconnect(); if (endereco.value) URL.revokeObjectURL(endereco.value); });
</script>

<template>
  <div ref="lugar" class="figura" :class="{ inteira }"><img v-if="endereco" :src="endereco" :alt="nome" draggable="false" /><small v-else-if="falhou">Essa imagem não abriu.</small></div>
</template>

<style>
.figura { display: grid; place-items: center start; height: 96px }
.figura img { max-width: 100%; max-height: 96px; object-fit: contain; border-radius: calc(var(--raio-campo) - 6px); box-shadow: 0 1px 5px #00000059 }
.figura.inteira { flex: 1; place-items: center; min-height: 0; height: auto; overflow: hidden; border-radius: var(--raio-campo); background: var(--campo) }
.figura.inteira img { max-height: 100%; min-height: 0; border-radius: 4px }
</style>
