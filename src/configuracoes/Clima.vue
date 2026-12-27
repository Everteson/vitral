<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import { buscarCidades, descrever, lerClima, type Clima } from "../clima";
import { config, mudar, type Cidade } from "../config";
import Icone from "../Icone.vue";
import Linha from "./Linha.vue";

const clima = ref<Clima | null>(null), erro = ref(""), lendo = ref(false);
const texto = ref(""), achadas = ref<Cidade[]>([]), aviso = ref("");
let espera = 0, pedido = 0;

watch(() => JSON.stringify(config.value.clima), async () => {
  const meu = ++pedido;
  lendo.value = true; erro.value = "";
  try { const c = await lerClima(); if (meu === pedido) clima.value = c; }
  catch (e) { if (meu === pedido) { clima.value = null; erro.value = (e as Error).message; } }
  if (meu === pedido) lendo.value = false;
}, { immediate: true });

watch(texto, (t) => {
  clearTimeout(espera); achadas.value = []; aviso.value = "";
  if (t.trim().length < 3) return;
  espera = window.setTimeout(async () => {
    try {
      const r = await buscarCidades(t.trim());
      if (t !== texto.value) return;
      achadas.value = r; aviso.value = r.length ? "" : "Nenhuma cidade com esse nome.";
    } catch (e) { aviso.value = (e as Error).message; }
  }, 350);
});
onBeforeUnmount(() => { clearTimeout(espera); pedido++; });

function escolher(cidade: Cidade) { texto.value = ""; void mudar({ clima: { usarWindows: false, cidade } }); }
</script>

<template>
  <h2>Clima</h2>
  <Linha :nome="clima && !lendo && !erro ? `Agora em ${clima.cidade}` : 'Agora'" :sobre="erro || (lendo ? 'Consultando…' : clima ? descrever(clima.codigo) : 'Escolha uma cidade abaixo.')">
    <strong v-if="clima && !lendo" class="graus">{{ clima.graus }}°</strong>
  </Linha>
  <Linha chave nome="Usar a localização do Windows" sobre="Desligada, vale a cidade escolhida." :ligada="config.clima.usarWindows" @trocar="(usarWindows) => mudar({ clima: { usarWindows } })" />
  <div class="cidade">
    <p v-if="config.clima.cidade" class="escolhida" :class="{ fora: config.clima.usarWindows }"><Icone nome="local" :tamanho="16" />{{ config.clima.cidade.nome }}<small>{{ config.clima.cidade.regiao }}</small></p>
    <input v-model="texto" type="text" spellcheck="false" :placeholder="config.clima.cidade ? 'Trocar cidade' : 'Escolher uma cidade'" aria-label="Buscar cidade" />
    <ul v-if="achadas.length">
      <li v-for="c in achadas" :key="`${c.lat},${c.lon}`"><button @click="escolher(c)">{{ c.nome }}<small>{{ c.regiao }}</small></button></li>
    </ul>
    <p v-if="aviso" class="aviso">{{ aviso }}</p>
  </div>
  <p class="fontes">Clima: Open-Meteo. Nome da cidade: © colaboradores do OpenStreetMap.</p>
</template>

<style>
.graus { font-size: 24px; font-weight: 500; font-variant-numeric: tabular-nums }
.cidade { margin-top: 6px; padding: 10px 12px; background: var(--campo); border-radius: var(--raio-campo) }
.cidade input { width: 100%; height: 34px; padding: 0 10px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: calc(var(--raio-campo) - 4px); user-select: text }
.cidade input:focus { box-shadow: inset 0 0 0 2px var(--ligado) }
.cidade input::placeholder { color: var(--texto-2) }
.cidade small { margin-left: 6px; font-size: var(--letra-2); color: var(--texto-2) }
.cidade .escolhida { display: flex; align-items: center; gap: 6px; margin-bottom: 8px }
.cidade .escolhida small { margin: 0 }
.cidade .fora { opacity: 0.55 }
.cidade ul { margin: 6px 0 0; padding: 0; list-style: none }
.cidade li button { display: block; width: 100%; height: auto; padding: 6px 10px; border-radius: calc(var(--raio-campo) - 4px); background: none; box-shadow: none }
.cidade li button:hover, .cidade li button:focus-visible { background: var(--botao) }
.fontes { margin: 10px 12px 0; font-size: var(--letra-2); color: var(--texto-2) }
.cidade .aviso { margin-top: 8px; font-size: var(--letra-2); color: var(--texto-2) }
</style>
