<script setup lang="ts">
// Soltou um arquivo ou uma pasta aqui, e aparece quem não deixa apagar ou mover.
import { ref, watch } from "vue";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { pulsoPreso, type QuemUsa } from "../ponte";
import { alvo, encerrar, icone, inteiroDe, mostrarProcesso } from "./estado";
const texto = ref(alvo.value), achado = ref<QuemUsa>(), erro = ref(""), olhando = ref(false);
let vez = 0;
async function olhar() {
  const c = texto.value.trim(), eu = ++vez;
  if (!c) return;
  olhando.value = true; erro.value = "";
  try { const a = await pulsoPreso(c); if (eu === vez) achado.value = a; } catch (e) { if (eu === vez) { erro.value = String(e); achado.value = undefined; } }
  if (eu === vez) olhando.value = false;
}
watch(alvo, (a) => { if (!a) return; texto.value = a; alvo.value = ""; void olhar(); }, { immediate: true });
async function fim(q: QuemUsa["quem"][number]) { await encerrar(q.nome, [q]); setTimeout(olhar, 400); }
</script>

<template>
  <div class="quem-usa">
    <form class="faixa-pulso" @submit.prevent="olhar"><label class="filtro-acervo"><Icone nome="pasta" :tamanho="14" /><input v-model="texto" type="text" spellcheck="false" placeholder="Solte um arquivo ou pasta na janela, ou cole o caminho" aria-label="Arquivo ou pasta" /></label><button class="com-nome" :disabled="!texto.trim() || olhando">{{ olhando ? "Olhando…" : achado ? "Olhar de novo" : "Quem está usando?" }}</button></form>
    <p v-if="erro" class="aviso-quem">{{ erro }}</p>
    <template v-else-if="achado">
      <p class="aviso-quem">{{ achado.quem.length ? `${achado.quem.length === 1 ? "Um programa está" : `${achado.quem.length} programas estão`} usando` : "Ninguém está usando" }} {{ achado.caminho }}{{ achado.olhados ? `. Olhei ${achado.olhados === 1 ? "o item" : `os ${inteiroDe(achado.olhados)} itens`} de dentro` : "" }}.{{ achado.parcial ? " A pasta é grande e parei no meio: pode haver mais alguém." : "" }}{{ achado.semAcesso ? ` ${achado.semAcesso === 1 ? "Um item só abre" : `${inteiroDe(achado.semAcesso)} itens só abrem`} para o próprio Windows ou para administrador, e ficou sem olhar.` : "" }}</p>
      <ul><li v-for="q in achado.quem" :key="q.pid"><IconeApp v-if="q.exe" :id="icone(q.exe)" :tamanho="28" /><Icone v-else nome="engrenagem" :tamanho="24" /><div><b>{{ q.nome }}</b><small v-for="a in q.arquivos" :key="a">{{ a }}</small><small v-if="q.quantos > q.arquivos.length">e mais {{ inteiroDe(q.quantos - q.arquivos.length) }}</small></div><button @click="mostrarProcesso(q.pid)">Ver o processo</button><button class="perigo" @click="fim(q)">Encerrar</button></li></ul>
    </template>
    <div v-else class="solte"><Icone nome="cadeado" :tamanho="34" /><p>"Este arquivo está em uso." Por quem?</p><small>Solte o arquivo ou a pasta aqui. No Acervo, use "Quem está usando?" no botão direito.</small></div>
  </div>
</template>

<style>
.quem-usa { display: flex; flex-direction: column; gap: 12px }
.quem-usa .filtro-acervo { flex: 1 }
.aviso-quem { padding: 0 4px; overflow-wrap: anywhere }
.quem-usa ul { display: grid; gap: 6px; margin: 0; padding: 0; overflow-y: auto; list-style: none; scrollbar-width: thin }
.quem-usa li { display: flex; align-items: center; gap: 14px; padding: 12px 14px; border-radius: var(--raio-campo); background: var(--campo) }
.quem-usa li > div { flex: 1; min-width: 0 }
.quem-usa li b { font-weight: 500 }
.quem-usa li small { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); color: var(--texto-2) }
.quem-usa li button { flex: none; width: auto; height: 32px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px) }
.quem-usa .perigo:hover { background: #c42b1c; color: #fff }
.quem-usa .solte { display: grid; flex: 1; place-content: center; justify-items: center; gap: 10px; text-align: center; border: 1.5px dashed var(--separador); border-radius: var(--raio-campo); color: var(--texto-2) }
.quem-usa .solte p { color: var(--texto) }
</style>
