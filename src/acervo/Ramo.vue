<script setup lang="ts">
// Um lugar da lateral, com a seta que mostra as pastas de dentro.
import { computed, ref, watch } from "vue";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { acervoRamos, type Ramo } from "../ponte";
import { atual, ir, LIXEIRA, novaAba, passo, semLugar } from "./abas";
import { abertos, trocarRamo } from "./lugares";
import { sobre, versao } from "./tarefas";

defineOptions({ name: "Ramo" });
/** `app` é o ícone do Windows; `icone`, um dos nossos. `filhos` já vem pronto em Este PC, que não é pasta. */
const props = withDefaults(defineProps<{ caminho: string; nome: string; nivel?: number; abre?: boolean; app?: string; icone?: NomeIcone; uso?: number; dica?: string; fixa?: boolean; proprio?: boolean }>(), { nivel: 0, abre: false, app: "", icone: undefined, uso: undefined, dica: "", fixa: false, proprio: false });
const emit = defineEmits<{ menu: [e: MouseEvent, caminho: string] }>();
const filhos = ref<Ramo[]>([]), some = ref(false), aberto = computed(() => props.abre && abertos.has(props.caminho)), aqui = computed(() => passo(atual.value).caminho.toLowerCase() === props.caminho.toLowerCase());
watch([aberto, versao], async ([a]) => { if (!a || props.proprio) return; filhos.value = await acervoRamos(props.caminho).catch(() => []); some.value = !filhos.value.length; }, { immediate: true });
/** Botão do meio, ou com Ctrl, abre em outra aba. */
function abrir(e: MouseEvent) { if (e.button === 1 || e.ctrlKey) void novaAba(props.caminho, null, false); else if (!e.button) void ir(atual.value, props.caminho); }
</script>

<template>
  <div class="ramo" :data-solta="semLugar(caminho) && caminho !== LIXEIRA ? undefined : caminho" :data-ramo="abre && !aberto ? caminho : undefined">
    <button v-if="abre && !some" class="seta" :aria-label="aberto ? 'Fechar' : 'Abrir'" :aria-expanded="aberto" :style="{ left: `${nivel * 12}px` }" @click="trocarRamo(caminho)"><Icone :nome="aberto ? 'baixo' : 'direita'" :tamanho="12" /></button>
    <button class="lugar" :class="{ aqui, solta: sobre === caminho, 'com-uso': uso !== undefined }" :style="{ paddingLeft: `${22 + nivel * 12}px` }" :title="dica || caminho" @click="abrir" @auxclick="abrir" @contextmenu.prevent="emit('menu', $event, caminho)">
      <Icone v-if="icone" :nome="icone" :tamanho="18" /><IconeApp v-else :id="app || 'tipo:pasta'" :tamanho="18" />
      <span>{{ nome }}<i v-if="uso !== undefined" class="uso" :class="{ 'quase-cheio': uso > 0.9 }"><b :style="{ width: `${uso * 100}%` }" /></i></span>
      <Icone v-if="fixa" nome="fixar" :tamanho="11" />
    </button>
  </div>
  <slot v-if="aberto" />
  <template v-if="aberto && !proprio"><Ramo v-for="r in filhos" :key="r.caminho" :caminho="r.caminho" :nome="r.nome" :abre="r.abre" :nivel="nivel + 1" @menu="(e, c) => emit('menu', e, c)" /></template>
</template>
