<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref } from "vue";
import { esperar } from "../cartoes";
import { config } from "../config";
import Icone from "../Icone.vue";
import { agrupar } from "./grupos";
import UmAviso from "./UmAviso.vue";
import { avisoFechar, avisosLer, avisosLimpar, type Aviso } from "../ponte";

const avisos = ref<Aviso[]>([]), erro = ref(""), lendo = ref(true);
let vivo = true;
async function ler() {
  try { const l = await avisosLer(); if (vivo) { avisos.value = l; erro.value = ""; } }
  catch (e) { if (vivo) erro.value = String(e); }
  lendo.value = false;
}
void esperar(ler());
// O Windows só avisa mudanças a app da loja; com a agenda aberta, conferir de vez em quando basta.
const bate = window.setInterval(ler, 3000);
onBeforeUnmount(() => { vivo = false; clearInterval(bate); });

const grupos = computed(() => agrupar(avisos.value, config.value.avisos.agrupar));
/** Os grupos que a pessoa abriu. */
const abertos = reactive(new Set<string>());
function alternar(id: string) { if (!abertos.delete(id)) abertos.add(id); }
async function tirar(l: Aviso[]) {
  avisos.value = avisos.value.filter((x) => !l.some((a) => a.id === x.id));
  // Um que o Windows já tirou não impede os outros.
  const r = await Promise.allSettled(l.map((a) => avisoFechar(a.id))), ruim = r.find((x) => x.status === "rejected");
  if (ruim) erro.value = String((ruim as PromiseRejectedResult).reason);
}
async function limpar() { avisos.value = []; await avisosLimpar().catch((e) => (erro.value = String(e))); }
</script>

<template>
  <article class="avisos placa" data-cartao>
    <header>
      <h1>Notificações<small v-if="avisos.length" class="conta">{{ avisos.length }}</small></h1>
      <button v-if="avisos.length" class="limpar" @click="limpar">Limpar</button>
    </header>
    <ul v-if="avisos.length">
      <li v-for="g in grupos" :key="g.id" :class="{ pilha: g.avisos.length > 1 && !abertos.has(g.id) }">
        <UmAviso :aviso="g.avisos[0]" :rotulo="g.avisos.length > 1 && !abertos.has(g.id) ? `Dispensar as ${g.avisos.length} de ${g.avisos[0].app}` : `Dispensar ${g.avisos[0].titulo || g.avisos[0].app}`" @tirar="tirar(abertos.has(g.id) ? [g.avisos[0]] : g.avisos)">
          <button v-if="g.avisos.length > 1" class="quantos" :aria-expanded="abertos.has(g.id)" :title="abertos.has(g.id) ? 'Mostrar só a mais nova' : `Mostrar as ${g.avisos.length}`" @click="alternar(g.id)">{{ g.avisos.length }}<Icone :nome="abertos.has(g.id) ? 'cima' : 'baixo'" :tamanho="12" /></button>
        </UmAviso>
        <template v-if="abertos.has(g.id)"><UmAviso v-for="a in g.avisos.slice(1)" :key="a.id" dentro :aviso="a" :rotulo="`Dispensar ${a.titulo || a.app}`" @tirar="tirar([a])" /></template>
      </li>
    </ul>
    <p v-else class="fraco">{{ erro || (lendo ? "Lendo…" : "Nenhuma notificação.") }}</p>
  </article>
</template>

<style>
.avisos { display: flex; flex-direction: column; min-height: 72px; padding: 12px }
/* Cresce até o topo da tela; daí em diante, rola. */
.coluna .placa.avisos { flex: 0 1 auto }
.avisos header { flex: none; display: flex; align-items: center; justify-content: space-between; min-height: 28px; padding: 0 6px }
.avisos h1 { font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.avisos .limpar { width: auto; padding: 0 10px; border-radius: var(--raio-campo) }
.avisos > p { padding: 2px 6px 4px }
.avisos ul { min-height: 0; margin: 6px 0 0; padding: 0; overflow-y: auto; list-style: none; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.avisos li + li { margin-top: 4px }
.avisos .conta { margin-left: 8px; padding: 0 7px; border-radius: 9px; font: 600 var(--letra-2)/18px var(--fonte); background: var(--ligado); color: var(--no-ligado); text-shadow: none; display: inline-block; vertical-align: 1px }
/* A beirada das outras, aparecendo embaixo da mais nova. */
.avisos .pilha { position: relative; padding-bottom: 5px }
.avisos .pilha::after { content: ""; position: absolute; inset: auto 10px 0; height: 4px; border-radius: 0 0 var(--raio-campo) var(--raio-campo); background: var(--campo) }
.avisos .aviso { position: relative }
.avisos .aviso.dentro { margin: 3px 0 0 30px }
.avisos .abrir { display: flex; align-items: flex-start; gap: 10px; width: 100%; height: auto; padding: 8px 34px 8px 10px; background: var(--campo); border-radius: var(--raio-campo) }
.avisos .abrir:hover { background: var(--botao) }
.avisos .abrir:active { scale: 1 }
.avisos .abrir > :is(img, svg, .icone-de-app) { flex: none; margin-top: 2px }
.avisos .abrir > span:not(.icone-de-app) { display: block; flex: 1; min-width: 0; line-height: 1.35 }
.avisos .abrir small { display: block; font-size: var(--letra-2); color: var(--texto-2) }
.avisos .abrir b { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 600 }
.avisos .abrir i { display: -webkit-box; overflow: hidden; font-style: normal; overflow-wrap: anywhere; -webkit-box-orient: vertical; -webkit-line-clamp: 2 }
.avisos .quantos { position: absolute; right: 6px; bottom: 6px; display: flex; gap: 3px; width: auto; height: 20px; padding: 0 7px; border-radius: var(--raio-chave); font-size: var(--letra-2) }
.avisos .aviso:has(.quantos) .abrir { padding-right: 52px }
.avisos .tirar { position: absolute; top: 4px; right: 4px; width: 26px; height: 26px; background: none }
.avisos .tirar:hover { background: var(--botao-foco) }
</style>
