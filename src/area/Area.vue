<script setup lang="ts">
// O menu do botão direito da área de trabalho. As linhas vêm do Windows, e quem executa a escolha também é ele.
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { usarPainel } from "../cartoes";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { areaEscolher, areaPronta, mostrarJanela, ouvir, type LinhaDaArea, type MenuDaArea } from "../ponte";

const raiz = ref<HTMLElement>(), menu = ref<HTMLElement>(), lado = ref<HTMLElement>();
const medir = usarPainel(raiz, true);
const dados = ref<MenuDaArea | null>(null), alto = ref(0), altoLado = ref(0), aberta = ref(-1), abertas = ref(new Set<LinhaDaArea>());
let espera = 0;
const LARGO = 280, VAO = 6, BEIRA = 8;
/** Nesta janela o menu fica num dos lados, e o que abre ao lado, no outro. */
const esquerda = computed(() => (dados.value?.ao_lado ? 0 : LARGO + VAO)), esquerdaLado = computed(() => (dados.value?.ao_lado ? LARGO + VAO : 0));
const prender = (y: number, h: number) => Math.max(BEIRA, Math.min(y, innerHeight - h - BEIRA));

ouvir("area", async (m) => {
  clearTimeout(espera); aberta.value = -1; altoLado.value = 0; abertas.value = new Set(); dados.value = m;
  if (!m) return;
  await nextTick();
  const h = menu.value!.offsetHeight;
  alto.value = prender(m.y + h + BEIRA <= innerHeight ? m.y : m.y - h, h);
  await nextTick(); await medir(); await mostrarJanela(); menu.value?.focus();
});
const sub = computed(() => {
  const v: { l: LinhaDaArea; nivel: number }[] = [];
  const junta = (x: LinhaDaArea[], nivel: number) => { for (const l of x) { v.push({ l, nivel }); if (l.sub.length && abertas.value.has(l)) junta(l.sub, nivel + 1); } };
  junta(dados.value?.linhas[aberta.value]?.sub ?? [], 0);
  return v;
});
/** O lado abre na altura da linha dele. */
async function abrir(i: number) {
  clearTimeout(espera);
  const nova = dados.value?.linhas[i]?.sub.length ? i : -1;
  if (nova === aberta.value) return;
  aberta.value = nova; abertas.value = new Set();
  await acertarLado();
}
async function acertarLado() {
  await nextTick();
  const b = menu.value?.querySelectorAll("button")[aberta.value];
  if (b && lado.value) altoLado.value = prender(alto.value + b.offsetTop - 6, lado.value.offsetHeight);
  await nextTick(); void medir();
}
const passar = (i: number) => { clearTimeout(espera); espera = window.setTimeout(() => void abrir(i), 130); };
function tocar(l: LinhaDaArea, i = -1) {
  if (l.apagada) return;
  if (!l.sub.length) return void areaEscolher(l.id);
  if (i >= 0) return void abrir(i);
  const n = new Set(abertas.value); if (!n.delete(l)) n.add(l); abertas.value = n; void acertarLado();
}
const nossos = (i: string) => (i && !i.includes(":") ? (i as NomeIcone) : undefined);

function tecla(e: KeyboardEvent) {
  const agora = document.activeElement as HTMLElement, noLado = !!lado.value?.contains(agora), v = [...((noLado ? lado.value : menu.value)?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])], i = v.indexOf(agora as HTMLButtonElement);
  if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); const p = e.key === "ArrowDown" ? 1 : -1; v[i < 0 ? (p > 0 ? 0 : v.length - 1) : (i + p + v.length) % v.length]?.focus(); }
  else if (e.key === "ArrowRight" && !noLado && i >= 0) { const q = [...menu.value!.querySelectorAll("button")].indexOf(v[i]); if (dados.value?.linhas[q].sub.length) void abrir(q).then(() => lado.value?.querySelector<HTMLElement>("button:not(:disabled)")?.focus()); }
  else if (e.key === "ArrowLeft" && noLado) menu.value?.querySelectorAll("button")[aberta.value]?.focus();
}
onMounted(() => { addEventListener("keydown", tecla); void areaPronta(); });
onBeforeUnmount(() => { removeEventListener("keydown", tecla); clearTimeout(espera); });
</script>

<template>
  <div ref="raiz" class="area" @contextmenu.prevent>
    <nav v-if="dados" ref="menu" class="menu-area placa" data-cartao role="menu" aria-label="Área de trabalho" tabindex="-1" :style="{ left: `${esquerda}px`, top: `${alto}px` }">
      <button v-for="(l, i) in dados.linhas" :key="i" role="menuitem" :disabled="l.apagada" :class="{ separa: l.separa, 'marcada-area': aberta === i }" :aria-haspopup="l.sub.length ? 'menu' : undefined" :aria-expanded="l.sub.length ? aberta === i : undefined" @pointerenter="passar(i)" @click="tocar(l, i)">
        <Icone v-if="nossos(l.icone)" :nome="nossos(l.icone)!" :tamanho="16" /><i v-else /><span>{{ l.nome }}</span><small v-if="l.tecla">{{ l.tecla }}</small><Icone v-if="l.sub.length" nome="direita" :tamanho="12" />
      </button>
    </nav>
    <nav v-if="sub.length" ref="lado" class="menu-area placa" data-cartao role="menu" :aria-label="dados?.linhas[aberta]?.nome" :style="{ left: `${esquerdaLado}px`, top: `${altoLado}px` }">
      <button v-for="({ l, nivel }, i) in sub" :key="i" :role="l.marca ? 'menuitemcheckbox' : 'menuitem'" :aria-checked="l.marca ? true : undefined" :disabled="l.apagada" :class="{ separa: l.separa }" :style="nivel ? { paddingLeft: `${10 + nivel * 16}px` } : undefined" @click="tocar(l)">
        <i v-if="l.marca || !l.icone" :class="l.marca" /><Icone v-else-if="nossos(l.icone)" :nome="nossos(l.icone)!" :tamanho="16" /><IconeApp v-else :id="l.icone" :tamanho="16" /><span>{{ l.nome }}</span><Icone v-if="l.sub.length" :nome="abertas.has(l) ? 'cima' : 'baixo'" :tamanho="12" />
      </button>
    </nav>
  </div>
</template>

<style>
.area { position: relative; height: 100%; font-size: var(--letra); text-shadow: var(--sombra-texto) }
.menu-area { position: absolute; width: 280px; max-height: calc(100vh - 16px); padding: 6px; overflow: hidden auto; scrollbar-width: none; border-radius: var(--raio-painel); outline: none; --placa: var(--placa-media) }
.menu-area button { position: relative; display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; height: 32px; padding: 0 10px; border-radius: var(--raio-campo); background: none; box-shadow: none }
.menu-area button:is(:hover, :focus-visible, .marcada-area) { background: var(--botao-foco) }
.menu-area button:active { scale: 1 }
.menu-area button > :is(svg, i, .icone-de-app) { flex: none }
.menu-area span:not(.icone-de-app) { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; text-align: left }
.menu-area small { font-size: var(--letra-2); color: var(--texto-2) }
.menu-area .separa { margin-top: 9px }
.menu-area .separa::before { content: ""; position: absolute; left: 6px; right: 6px; top: -5px; height: 1px; background: var(--separador) }
.menu-area i { display: grid; place-items: center; width: 16px; height: 16px }
.menu-area i.ponto::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--ligado) }
.menu-area i.certo::before { content: ""; width: 9px; height: 5px; border: solid var(--ligado); border-width: 0 0 2px 2px; translate: 0 -1px; rotate: -45deg }
</style>
