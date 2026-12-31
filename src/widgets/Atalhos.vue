<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { App, Widget } from "../config";
import { config } from "../config";
import IconeApp from "../IconeApp.vue";
import { appsSugerir, iniciarAgir } from "../ponte";
const props = defineProps<{ w: Widget }>();
const sugeridos = ref<App[]>([]);
watch(() => props.w.apps ?? config.value.dash.apps, async (a) => { if (!a) sugeridos.value = await appsSugerir().catch(() => []); }, { immediate: true });
const apps = computed(() => (props.w.apps ?? config.value.dash.apps ?? sugeridos.value).slice(0, { p: 4, m: 8, g: 16 }[props.w.tam as "p"] ?? 8));
</script>

<template>
  <div class="w-atalhos"><button v-for="a in apps" :key="a.id" :title="a.nome" @click="iniciarAgir('abrir', a.id)"><IconeApp :id="a.id" :tamanho="w.tam === 'p' ? 40 : 36" /><span v-if="w.tam === 'g'">{{ a.nome }}</span></button><p v-if="!apps.length" class="vazio">Escolha os apps nas configurações.</p></div>
</template>

<style>
.w-atalhos { display: grid; grid-template: repeat(2, 1fr) / repeat(4, 1fr); height: 100%; padding: 12px; gap: 4px }
.tam-p .w-atalhos { grid-template-columns: repeat(2, 1fr) }
.tam-g .w-atalhos { grid-template-rows: repeat(4, 1fr) }
.w-atalhos button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; width: 100%; height: 100%; min-width: 0; border-radius: var(--raio-campo); background: none; box-shadow: none }
.w-atalhos button:hover { background: var(--botao) }
.w-atalhos span:not(.icone-de-app) { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 11px }
</style>
