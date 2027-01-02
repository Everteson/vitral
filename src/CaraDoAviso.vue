<script setup lang="ts">
// Quem mandou a notificação: a foto que veio nela com o ícone do app no canto, ou só o ícone.
import { computed, watch } from "vue";
import { config } from "./config";
import Icone from "./Icone.vue";
import ImagemApp from "./ImagemApp.vue";
import { icones, pedirIcone } from "./icones";
import type { Aviso } from "./ponte";
const props = defineProps<{ aviso: Aviso; tamanho: number; /** Sem o app no canto: ele já foi dito. */ semApp?: boolean }>();
// O desenho que o Windows tem do app enche o quadro; o que vem com o aviso costuma ter uma borda vazia, e fica para quem não tem outro.
const icone = computed(() => icones.get(props.aviso.appId) ?? props.aviso.icone);
watch(() => props.aviso.appId, (id) => { if (id) void pedirIcone(id); }, { immediate: true });
</script>

<template>
  <span class="cara" :style="{ width: `${tamanho}px`, height: `${tamanho}px` }">
    <template v-if="aviso.rosto && config.avisos.imagens">
      <img class="rosto" :class="{ redondo: aviso.redondo }" :src="aviso.rosto" alt="" />
      <span v-if="!semApp && icone" class="de-quem"><ImagemApp :src="icone" :tamanho="Math.round(tamanho * 0.44)" /></span>
    </template>
    <ImagemApp v-else-if="icone" :src="icone" :tamanho="Math.min(tamanho, 28)" />
    <Icone v-else nome="aviso" :tamanho="26" />
  </span>
</template>

<style>
.cara { position: relative; display: grid; flex: none; place-items: center }
.cara .rosto { width: 100%; height: 100%; object-fit: cover; border-radius: 26% }
.cara .rosto.redondo { border-radius: 50% }
.cara .de-quem { position: absolute; right: -4px; bottom: -4px; padding: 1px; border-radius: 30%; background: var(--fundo-do-selo, #0c1820e6) }
</style>
