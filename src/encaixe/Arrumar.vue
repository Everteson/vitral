<script setup lang="ts">
// Win + Z: onde a janela da frente vai ficar. Com as setas e Enter, com o número da parte, ou clicando.
import { computed, onMounted, ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import IconeApp from "../IconeApp.vue";
import { encaixeEscolha, encaixeGuardar, encaixeUsar, encaixeVoltar, fecharJanela, type EscolhaDeEncaixe } from "../ponte";
const raiz = ref<HTMLElement>(), dados = ref<EscolhaDeEncaixe>(), foco = ref({ d: 0, p: 0 }), dizer = ref("");
usarPainel(raiz);
const lido = esperar(encaixeEscolha()).then((d) => { dados.value = d; foco.value = { d: d.atual, p: 0 }; });
const titulo = computed(() => dados.value?.janela || "Nenhuma janela na frente");
const usar = (d: number, p: number) => void encaixeUsar(d, dados.value?.janela ? p : null).then(() => { if (!dados.value?.janela && dados.value) dados.value.atual = d; });
async function guardar() { const n = await encaixeGuardar(); if (dados.value) dados.value.guardada = n; dizer.value = n === 1 ? "Uma janela guardada" : `${n} janelas guardadas`; }
/** As setas andam entre as partes, e passam de uma divisão para a outra. */
function tecla(e: KeyboardEvent) {
  const l = dados.value?.divisoes; if (!l?.length) return;
  const { d, p } = foco.value, n = l[d][1].length;
  if (/^[1-9]$/.test(e.key)) { const q = +e.key - 1; if (q < n) usar(d, q); }
  else if (e.key === "Enter") { if (e.target instanceof HTMLButtonElement && e.target.closest("footer")) return; usar(d, p); }
  else if (e.key === "ArrowRight") foco.value = p + 1 < n ? { d, p: p + 1 } : { d: (d + 1) % l.length, p: 0 };
  else if (e.key === "ArrowLeft") { const a = (d + l.length - 1) % l.length; foco.value = p ? { d, p: p - 1 } : { d: a, p: l[a][1].length - 1 }; }
  else if (e.key === "ArrowDown" || e.key === "ArrowUp") { const q = d + (e.key === "ArrowDown" ? 3 : -3); if (q >= 0 && q < l.length) foco.value = { d: q, p: 0 }; }
  else return;
  e.preventDefault();
}
onMounted(async () => { await lido.catch((e) => (dizer.value = String(e))); raiz.value?.focus(); });
addEventListener("keydown", tecla);
</script>

<template>
  <div ref="raiz" class="arrumar placa" data-cartao tabindex="-1" @contextmenu.prevent>
    <header><IconeApp v-if="dados?.app" :id="dados.app" :tamanho="20" /><b>{{ titulo }}</b></header>
    <div class="divisoes">
      <figure v-for="([nome, partes], d) in dados?.divisoes" :key="d" :class="{ atual: d === dados?.atual }">
        <div :style="{ aspectRatio: dados?.proporcao }"><button v-for="([x, y, l, a], p) in partes" :key="p" tabindex="-1" :class="{ foco: foco.d === d && foco.p === p }" :aria-label="`${nome}, parte ${p + 1}`" :style="{ left: `${x * 100}%`, top: `${y * 100}%`, width: `${l * 100}%`, height: `${a * 100}%` }" @pointerenter="foco = { d, p }" @click="usar(d, p)"><i>{{ foco.d === d ? p + 1 : "" }}</i></button></div>
        <figcaption>{{ nome }}</figcaption>
      </figure>
    </div>
    <footer><small>{{ dizer || "Ou arraste com Shift" }}</small><button class="com-nome" title="Guarda onde está cada janela agora" @click="guardar">Guardar arrumação</button><button class="com-nome" :disabled="!dados?.guardada" title="Leva cada janela de volta para onde estava" @click="encaixeVoltar(); fecharJanela()">Voltar para ela</button></footer>
  </div>
</template>

<style>
.arrumar { position: absolute; inset: 0; display: flex; flex-direction: column; border-radius: var(--raio-painel); outline: 0; --placa: var(--placa-cheia); font-size: var(--letra); text-shadow: var(--sombra-texto) }
.arrumar header { display: flex; flex: none; align-items: center; gap: 10px; height: 48px; padding: 0 20px }
.arrumar header b { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 600 }
.arrumar .divisoes { display: grid; flex: 1; grid-template-columns: repeat(3, 1fr); align-content: start; gap: 12px 14px; min-height: 0; padding: 2px 20px 10px }
.arrumar figure { margin: 0; text-align: center }
.arrumar figure > div { position: relative; width: 100%; max-height: 84px; margin: 0 auto }
.arrumar figure button { position: absolute; display: grid; width: auto; height: auto; padding: 2px; border-radius: 0; background: none; box-shadow: none; scale: 1 }
.arrumar figure i { display: grid; place-items: center; width: 100%; height: 100%; font-style: normal; font-size: var(--letra-2); border-radius: calc(var(--raio-chave) / 2); background: var(--botao); box-shadow: inset 0 0 0 1px var(--separador) }
.arrumar figure .foco i { background: var(--ligado); color: var(--no-ligado); text-shadow: none; font-weight: 600 }
.arrumar figcaption { margin-top: 4px; font-size: var(--letra-2); color: var(--texto-2) }
.arrumar .atual figcaption { color: var(--texto); font-weight: 600 }
.arrumar footer { display: flex; flex: none; align-items: center; gap: 8px; height: 54px; padding: 0 14px 0 20px; border-top: 1px solid var(--separador) }
.arrumar footer small { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
.arrumar .com-nome { flex: none; width: auto; height: 32px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px) }
</style>
