<script setup lang="ts">
import Icone from "../Icone.vue";
import CaraDoAviso from "../CaraDoAviso.vue";
import { config } from "../config";
import { avisoAbrir, type Aviso } from "../ponte";
import Responder from "../Responder.vue";

/** `dentro`: está na lista aberta de um grupo, onde o app já foi dito. `rotulo` é o que o botão de dispensar faz. */
defineProps<{ aviso: Aviso; dentro?: boolean; rotulo: string }>();
defineEmits<{ tirar: [] }>();

function faz(t: number) {
  const m = Math.floor((Date.now() - t) / 60000);
  if (m < 1) return "agora";
  if (m < 60) return `${m} min`;
  if (m < 1440) return `${Math.floor(m / 60)} h`;
  return new Date(t).toLocaleDateString("pt-BR", { day: "numeric", month: "short" }).replace(".", "");
}
</script>

<template>
  <div class="aviso" :class="{ dentro }">
    <button class="abrir" :title="`Abrir ${aviso.app}`" @click="avisoAbrir(aviso.id)">
      <CaraDoAviso v-if="!dentro || (aviso.rosto && config.avisos.imagens)" :aviso="aviso" :tamanho="dentro ? 24 : 32" :sem-app="dentro" />
      <span><small>{{ dentro ? faz(aviso.quando) : `${aviso.app}, ${faz(aviso.quando)}` }}</small><b v-if="aviso.titulo">{{ aviso.titulo }}</b><i v-if="aviso.texto">{{ aviso.texto }}</i><img v-if="aviso.figura && config.avisos.imagens" class="figura" :src="aviso.figura" alt="" /></span>
    </button>
    <button class="tirar" :aria-label="rotulo" :title="rotulo" @click="$emit('tirar')"><Icone nome="fechar" :tamanho="12" /></button>
    <slot />
    <Responder v-if="aviso.campo != null" :aviso="aviso" @enviada="$emit('tirar')" />
  </div>
</template>
