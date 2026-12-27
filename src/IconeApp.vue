<script lang="ts">
import { reactive } from "vue";
/** Vale para a janela inteira: o mesmo app aparece nos fixados, na lista e na busca. */
const prontos = reactive(new Map<string, string | null>());
</script>
<script setup lang="ts">
// Ícone de um app ou arquivo. Só pede ao Windows quando chega perto de aparecer, porque a lista tem centenas.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "./Icone.vue";
import ImagemApp from "./ImagemApp.vue";
import { appIcone } from "./ponte";

const props = withDefaults(defineProps<{ id: string; tamanho?: number }>(), { tamanho: 32 });
const lugar = ref<HTMLElement>();
let olho: IntersectionObserver | undefined;
function pedir() { if (!prontos.has(props.id)) { prontos.set(props.id, null); const id = props.id; void appIcone(id).then((x) => prontos.set(id, x)).catch(() => {}); } }
onMounted(() => { olho = new IntersectionObserver(([e]) => { if (e.isIntersecting) { pedir(); olho?.disconnect(); } }, { rootMargin: "200px" }); if (lugar.value) olho.observe(lugar.value); });
onBeforeUnmount(() => olho?.disconnect());
watch(() => props.id, pedir);
</script>

<template>
  <span ref="lugar" class="icone-de-app" :style="{ width: `${tamanho}px`, height: `${tamanho}px` }"><ImagemApp v-if="prontos.get(id)" :src="prontos.get(id)" :tamanho="tamanho" /><Icone v-else nome="janelas" :tamanho="Math.round(tamanho * 0.7)" /></span>
</template>

<style>
.icone-de-app { display: grid; flex: none; place-items: center }
</style>
