<script setup lang="ts">
// Espaço mostra o arquivo por cima da lista. As setas passam para o próximo, e Espaço ou Esc fecham.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import Icone from "../Icone.vue";
import { acervoJanela } from "../ponte";
import Visto from "./Visto.vue";
const props = defineProps<{ caminho: string; icone: string; nuvem: boolean; /** "3 de 18". Vazio quando não veio de uma lista. */ onde: string; sobre: string }>();
const emit = defineEmits<{ fechar: []; andar: [quanto: number]; abrir: [] }>();
const nome = computed(() => props.caminho.slice(props.caminho.lastIndexOf("\\") + 1)), visto = ref<InstanceType<typeof Visto>>(), caixa = ref<HTMLElement>(), cheia = ref(false), quieto = ref(false);
function trocarCheia() { cheia.value = !cheia.value; void acervoJanela("cheia"); }
function fechar() { if (cheia.value) trocarCheia(); emit("fechar"); }
// Em tela cheia os botões somem quando o mouse para.
let sono = 0;
function mexeu() { quieto.value = false; clearTimeout(sono); if (cheia.value) sono = window.setTimeout(() => (quieto.value = true), 2200); }
onMounted(() => caixa.value?.focus()); onBeforeUnmount(() => { clearTimeout(sono); if (cheia.value) void acervoJanela("cheia"); });
/** Diz se a tecla era daqui. */
function tecla(e: KeyboardEvent) {
  const fazer: Record<string, () => unknown> = { " ": fechar, Escape: () => (cheia.value ? trocarCheia() : fechar()), Enter: () => { fechar(); emit("abrir"); }, ArrowRight: () => (e.shiftKey ? visto.value?.pular(5) : emit("andar", 1)), ArrowLeft: () => (e.shiftKey ? visto.value?.pular(-5) : emit("andar", -1)), ArrowDown: () => emit("andar", 1), ArrowUp: () => emit("andar", -1), k: () => visto.value?.trocar(), f: trocarCheia };
  // Rolando um texto, as setas de cima e baixo são dele.
  if (e.target instanceof HTMLPreElement && ["ArrowDown", "ArrowUp"].includes(e.key)) return true;
  const a = fazer[e.key.length === 1 ? e.key.toLowerCase() : e.key];
  if (!a || e.ctrlKey || e.altKey) return false;
  // Espaço num botão com foco apertaria ele.
  e.preventDefault(); if (!(e.repeat && [" ", "Enter"].includes(e.key))) void a();
  return true;
}
defineExpose({ tecla });
</script>

<template>
  <div class="espiada" :class="{ cheia, quieto }" @click.self="fechar" @pointermove="mexeu">
    <section ref="caixa" tabindex="-1" role="dialog" :aria-label="nome">
      <header>
        <b :title="caminho">{{ nome }}</b><small>{{ [onde, sobre].filter(Boolean).join(", ") }}</small>
        <button v-if="onde" aria-label="Anterior" title="Anterior (←)" @click="emit('andar', -1)"><Icone nome="esquerda" /></button><button v-if="onde" aria-label="Próximo" title="Próximo (→)" @click="emit('andar', 1)"><Icone nome="direita" /></button>
        <button aria-label="Tela cheia" title="Tela cheia (F)" @click="trocarCheia"><Icone nome="telaCheia" /></button><button class="com-nome" @click="fechar(); emit('abrir')">Abrir</button><button aria-label="Fechar" title="Fechar (Espaço)" @click="fechar"><Icone nome="fechar" :tamanho="12" /></button>
      </header>
      <Visto ref="visto" :caminho="caminho" :icone="icone" :nuvem="nuvem" @cheia="trocarCheia" @abrir="emit('abrir')"><template #pasta><slot name="pasta" /></template></Visto>
    </section>
  </div>
</template>

<style>
.espiada { position: absolute; z-index: 4; inset: 40px 0 0; display: grid; place-items: center; background: #00000073 }
.espiada > section { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: 10px; width: calc(100% - 72px); height: calc(100% - 44px); padding: 10px 14px 14px; border-radius: min(16px, var(--raio-painel)); outline: 0; background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 16px 48px #00000080 }
.espiada header { display: flex; align-items: center; gap: 4px; min-width: 0 }
.espiada header b { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.espiada header small { flex: 1 0 auto; margin-left: 10px; color: var(--texto-2) }
.espiada header button { flex: none; width: 30px; height: 30px; background: none; box-shadow: none }
.espiada header button:hover { background: var(--botao-foco) }
.espiada header .com-nome { width: auto; margin: 0 4px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px); background: var(--botao) }
.espiada.cheia { position: fixed; z-index: 9; inset: 0; background: #000 }
.espiada.cheia > section { position: relative; width: 100%; height: 100%; padding: 0; border-radius: 0; background: #000; box-shadow: none; grid-template-rows: minmax(0, 1fr) }
.espiada.cheia header { position: absolute; z-index: 1; inset: 0 0 auto; padding: 12px 16px 28px; background: linear-gradient(#000000b3, transparent); color: #fff; transition: opacity 0.25s }
.espiada.cheia .visto-video { position: relative; display: block }
.espiada.cheia .visto-video .tocador-acervo { position: absolute; left: 50%; bottom: 24px; width: min(900px, calc(100% - 48px)); translate: -50% 0; transition: opacity 0.25s }
.espiada.quieto { cursor: none }
.espiada.quieto :is(header, .tocador-acervo) { opacity: 0 }
@media (prefers-reduced-motion: reduce) { .espiada :is(header, .tocador-acervo) { transition: none !important } }
</style>
