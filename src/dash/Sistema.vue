<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { esperar } from "../cartoes";
import { sistemaLer, type Medida } from "../ponte";
const medidas = ref<Medida[]>([]);
const ler = async () => { medidas.value = (await sistemaLer()).slice(0, 5); };
// A primeira leitura é curta e pega o próprio painel abrindo; a segunda vem logo para corrigir.
void esperar(ler());
window.setTimeout(ler, 700);
const bate = window.setInterval(ler, 1500);
onBeforeUnmount(() => clearInterval(bate));
</script>

<template>
  <article class="sistema placa" data-cartao>
    <div v-for="m in medidas" :key="m.nome" role="meter" :aria-label="m.nome" :aria-valuenow="Math.round(m.uso * 100)" aria-valuemin="0" aria-valuemax="100"><span>{{ m.nome }}</span><i :class="{ alto: m.uso >= 0.9 }"><b :style="{ transform: `scaleX(${m.uso.toFixed(3)})` }" /></i><small v-if="m.graus" class="graus">{{ Math.round(m.graus) }} °C</small><small>{{ Math.round(m.uso * 100) }}%</small></div>
  </article>
</template>

<style>
.sistema { grid-area: sistema; display: flex; flex-direction: column; justify-content: space-evenly; padding: 8px 18px }
.sistema div { display: flex; align-items: center; gap: 12px }
.sistema span { width: 34px }
.sistema i { flex: 1; height: 6px; overflow: hidden; border-radius: var(--raio-chave); background: var(--apagado) }
.sistema b { display: block; height: 100%; background: var(--ligado); transform-origin: left; transition: transform 0.5s var(--curva) }
.sistema .alto b { background: var(--alerta) }
.sistema .graus { white-space: nowrap }
.sistema small { min-width: 36px; text-align: right; font-size: var(--letra-2); color: var(--texto-2); font-variant-numeric: tabular-nums }
</style>
