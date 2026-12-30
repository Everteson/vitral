<script setup lang="ts" generic="T extends { id: string }">
// Uma lista de colunas que só desenha as linhas à vista. Clicar no título ordena.
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icone from "../Icone.vue";

export interface Coluna { id: string; nome: string; largura: string; /** Números ficam à direita. */ num?: boolean; /** Escrito por cima do título: o total. */ total?: string }
const props = defineProps<{ linhas: T[]; colunas: Coluna[]; ordem: string; desce: boolean; escolhida?: string; vazia?: string; nome: string }>();
const emit = defineEmits<{ ordenar: [coluna: string]; escolher: [linha: T]; abrir: [linha: T]; menu: [e: MouseEvent, linha: T]; tecla: [e: KeyboardEvent, linha: T | undefined] }>();
const ALTO = 32, caixa = ref<HTMLElement>(), topo = ref(0), alto = ref(600);
const grade = computed(() => props.colunas.map((c) => c.largura).join(" "));
const de = computed(() => Math.max(0, Math.floor(topo.value / ALTO) - 4)), vistas = computed(() => props.linhas.slice(de.value, de.value + Math.ceil(alto.value / ALTO) + 9));
const olho = new ResizeObserver(([e]) => (alto.value = e.contentRect.height));
onMounted(() => { if (caixa.value) olho.observe(caixa.value); });
onBeforeUnmount(() => olho.disconnect());
async function andar(e: KeyboardEvent) {
  const i = props.linhas.findIndex((l) => l.id === props.escolhida), n = props.linhas.length, folha = Math.floor(alto.value / ALTO) - 1;
  const vai = { ArrowDown: i + 1, ArrowUp: i < 0 ? 0 : i - 1, PageDown: i + folha, PageUp: i - folha, Home: 0, End: n - 1 }[e.key];
  if (vai === undefined || !n) return emit("tecla", e, props.linhas[i]);
  e.preventDefault();
  const k = Math.min(n - 1, Math.max(0, vai)), c = caixa.value!;
  emit("escolher", props.linhas[k]);
  await nextTick();
  if (k * ALTO < c.scrollTop) c.scrollTop = k * ALTO; else if ((k + 1) * ALTO > c.scrollTop + alto.value) c.scrollTop = (k + 1) * ALTO - alto.value;
}
</script>

<template>
  <div class="tabela-pulso" role="table" :aria-label="nome">
    <div class="titulos" role="row" :style="{ gridTemplateColumns: grade }">
      <button v-for="c in colunas" :key="c.id" role="columnheader" :class="{ num: c.num }" :aria-sort="ordem === c.id ? (desce ? 'descending' : 'ascending') : 'none'" @click="emit('ordenar', c.id)"><b v-if="c.total">{{ c.total }}</b><span>{{ c.nome }}<Icone v-if="ordem === c.id" :nome="desce ? 'baixo' : 'cima'" :tamanho="10" /></span></button>
    </div>
    <div ref="caixa" class="corpo" tabindex="0" @scroll.passive="topo = ($event.target as HTMLElement).scrollTop" @keydown="andar">
      <div :style="{ height: `${linhas.length * ALTO}px` }">
        <div v-for="(l, i) in vistas" :key="l.id" class="linha" role="row" :class="{ escolhida: l.id === escolhida }" :aria-selected="l.id === escolhida" :style="{ gridTemplateColumns: grade, transform: `translateY(${(de + i) * ALTO}px)` }" @click="emit('escolher', l)" @dblclick="emit('abrir', l)" @contextmenu.prevent="emit('escolher', l); emit('menu', $event, l)"><slot :l="l" /></div>
      </div>
      <p v-if="!linhas.length" class="nada">{{ vazia ?? "Nada por aqui." }}</p>
    </div>
  </div>
</template>

<style>
.tabela-pulso { display: grid; grid-template-rows: auto minmax(0, 1fr); min-width: 0; min-height: 0; overflow: hidden; border-radius: var(--raio-campo); background: var(--campo) }
.tabela-pulso .titulos { display: grid; padding: 0 14px 0 8px; border-bottom: 1px solid var(--separador) }
.tabela-pulso .titulos button { display: flex; flex-direction: column; align-items: flex-start; justify-content: flex-end; width: auto; min-width: 0; height: auto; min-height: 34px; padding: 6px 8px; border-radius: 0; background: none; box-shadow: none; font-size: var(--letra-2); color: var(--texto-2) }
.tabela-pulso .titulos .num { align-items: flex-end }
.tabela-pulso .titulos button:hover { color: var(--texto) }
.tabela-pulso .titulos button:active { scale: 1 }
.tabela-pulso .titulos b { font-size: var(--letra-titulo); font-weight: 500; line-height: 20px; color: var(--texto); font-variant-numeric: tabular-nums; white-space: nowrap }
.tabela-pulso .titulos span { display: flex; align-items: center; gap: 4px; white-space: nowrap }
.tabela-pulso .titulos [aria-sort$="ending"] { color: var(--texto); font-weight: 600 }
.tabela-pulso .corpo { position: relative; overflow: hidden auto; outline: 0; scrollbar-width: thin; scrollbar-gutter: stable; scrollbar-color: var(--apagado) transparent }
.tabela-pulso .corpo > div { position: relative }
.tabela-pulso .linha { position: absolute; inset: 0 0 auto; display: grid; height: 32px; padding: 0 3px 0 8px }
.tabela-pulso .linha:hover { background: var(--botao) }
.tabela-pulso .linha.escolhida { background: var(--botao-foco) }
.tabela-pulso .corpo:focus-visible .escolhida { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.tabela-pulso .linha > * { min-width: 0; padding: 0 8px; line-height: 32px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.tabela-pulso .linha .num { text-align: right; font-variant-numeric: tabular-nums }
.tabela-pulso .linha .fraco { color: var(--texto-2) }
.tabela-pulso .linha .zero { opacity: 0.45 }
.tabela-pulso .linha .com-icone { display: flex; align-items: center; gap: 8px }
.tabela-pulso .linha .com-icone > svg { flex: none }
.tabela-pulso .linha .com-icone > span:not(.icone-de-app) { overflow: hidden; text-overflow: ellipsis }
.tabela-pulso .nada { position: absolute; inset: 0; display: grid; place-items: center; padding: 20px; text-align: center; color: var(--texto-2) }
</style>
