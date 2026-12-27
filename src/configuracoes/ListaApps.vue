<script setup lang="ts">
// Lista de apps que se busca, ordena e tira. Serve para o dashboard e para o dock.
import { computed, ref } from "vue";
import type { App } from "../config";
import Icone from "../Icone.vue";
import { appsListar } from "../ponte";
import { sem, subir } from "./listas";

const props = defineProps<{ apps: App[]; maximo: number }>();
const emit = defineEmits<{ mudar: [apps: App[]] }>();
const todos = ref<App[]>([]), busca = ref(""), erro = ref("");
const achados = computed(() => {
  const t = busca.value.trim().toLowerCase();
  return t.length < 2 ? [] : todos.value.filter((a) => a.nome.toLowerCase().includes(t) && !props.apps.some((b) => b.id === a.id)).slice(0, 5);
});
async function preparar() { if (!todos.value.length) todos.value = await appsListar().catch((e) => { erro.value = `Não li os apps: ${e}`; return []; }); }
const guardar = (l: App[]) => emit("mudar", l.map(({ id, nome }) => ({ id, nome })));
function por(a: App) { busca.value = ""; guardar([...props.apps, a]); }
</script>

<template>
  <h3>Apps <small>{{ apps.length }} de {{ maximo }}</small></h3>
  <ul class="grupo">
    <li v-for="(a, i) in apps" :key="a.id"><span>{{ a.nome }}</span><button :disabled="!i" :aria-label="`Subir ${a.nome}`" @click="guardar(subir(apps, i))"><Icone nome="cima" :tamanho="14" /></button><button :aria-label="`Tirar ${a.nome}`" @click="guardar(sem(apps, i))"><Icone nome="fechar" :tamanho="12" /></button></li>
    <li v-if="apps.length < maximo"><input v-model="busca" type="text" spellcheck="false" placeholder="Adicionar um app instalado" aria-label="Buscar app" @focus="preparar" /></li>
    <li v-for="a in achados" :key="a.id"><button class="achado" @click="por(a)"><Icone nome="mais" :tamanho="14" />{{ a.nome }}</button></li>
  </ul>
  <p v-if="erro" class="fontes">{{ erro }}</p>
</template>
