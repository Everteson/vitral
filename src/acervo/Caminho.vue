<script setup lang="ts">
// O caminho em pedaços clicáveis. Clicar no vazio, ou Ctrl + L, vira texto para digitar.
import { computed, nextTick, ref, watch } from "vue";
import Icone from "../Icone.vue";
import { digitar, dizer, ir, LIXEIRA, novaAba, passo, PC, REDE, semLugar, type Aba } from "./abas";
import { sobre } from "./tarefas";
import { lugares } from "./lugares";
import { tema } from "../temas";

const props = defineProps<{ aba: Aba }>();
const digitando = ref(false), texto = ref(""), campo = ref<HTMLInputElement>(), trilho = ref<HTMLElement>();
const caminho = computed(() => passo(props.aba).caminho);
const pedacos = computed(() => {
  const c = caminho.value;
  if (!c || c === PC || c === LIXEIRA || c === REDE) return [];
  const rede = c.startsWith("\\\\"), partes = c.split("\\").filter(Boolean), v = [];
  let ate = rede ? `\\\\${partes.splice(0, 2).join("\\")}` : `${partes.shift()}\\`;
  v.push({ nome: rede ? ate : (lugares.value.find((l) => l.caminho === ate)?.nome ?? ate.slice(0, 2)), caminho: ate });
  for (const p of partes) { ate = ate.endsWith("\\") ? ate + p : `${ate}\\${p}`; v.push({ nome: p, caminho: ate }); }
  return v;
});
// Caminho comprido mostra o fim, que é onde a pessoa está.
watch([pedacos, tema], async () => { digitando.value = false; await nextTick(); if (trilho.value) trilho.value.scrollLeft = 1e6; }, { immediate: true });
const raiz = computed(() => caminho.value === LIXEIRA ? { nome: "Lixeira", icone: "lixeira" as const, caminho: LIXEIRA } : caminho.value === REDE || caminho.value.startsWith("\\\\") ? { nome: "Rede", icone: "cabo" as const, caminho: REDE } : (caminho.value ? { nome: "Este PC", icone: "monitor" as const, caminho: PC } : { nome: "Início", icone: "casa" as const, caminho: "" }));
async function editar() { texto.value = /^[a-z]{2,}:$|^$/.test(caminho.value) ? "" : caminho.value; digitando.value = true; await nextTick(); campo.value?.select(); }
async function mandar() { try { await digitar(props.aba, texto.value); digitando.value = false; } catch (e) { dizer(e); campo.value?.select(); } }
function clicar(e: MouseEvent, c: string) { if (e.button === 1 || e.ctrlKey) void novaAba(c, null, false); else if (!e.button) void ir(props.aba, c); }
defineExpose({ editar });
</script>

<template>
  <div class="caminho" @click.self="editar">
    <input v-if="digitando" ref="campo" v-model="texto" type="text" spellcheck="false" aria-label="Caminho" @keydown.enter="mandar" @keydown.esc.stop="digitando = false" @blur="digitando = false" />
    <template v-else>
      <button class="raiz" :aria-label="raiz.nome" :title="raiz.nome" @click="clicar($event, raiz.caminho)"><Icone :nome="raiz.icone" :tamanho="16" /></button>
      <div ref="trilho" class="trilho" @click.self="editar">
        <span v-if="!pedacos.length">{{ raiz.nome }}</span>
        <template v-for="p in pedacos" :key="p.caminho"><Icone nome="direita" :tamanho="12" /><button :data-solta="semLugar(p.caminho) ? undefined : p.caminho" :class="{ solta: sobre === p.caminho }" @click="clicar($event, p.caminho)" @auxclick="clicar($event, p.caminho)">{{ p.nome }}</button></template>
      </div>
    </template>
  </div>
</template>

<style>
.caminho { display: flex; flex: 1; align-items: center; min-width: 0; height: 32px; padding: 0 6px; border-radius: var(--raio-campo); background: var(--campo); cursor: text }
.caminho input { width: 100%; height: 100%; padding: 0 6px; border: 0; outline: 0; font: inherit; color: var(--texto); background: none; user-select: text }
.caminho:focus-within:has(input) { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.caminho .trilho { display: flex; flex: 1; align-items: center; min-width: 0; height: 100%; overflow-x: auto; scrollbar-width: none }
.caminho .trilho > span { padding: 0 6px; cursor: default }
.caminho svg { flex: none }
.caminho .trilho > svg { opacity: 0.5 }
.caminho button { flex: none; width: auto; height: 24px; padding: 0 7px; white-space: nowrap; border-radius: calc(var(--raio-campo) / 2); background: none; box-shadow: none }
.caminho button:hover { background: var(--botao-foco) }
</style>
