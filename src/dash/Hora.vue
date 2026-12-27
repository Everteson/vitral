<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
const agora = ref(new Date());
const bate = window.setInterval(() => (agora.value = new Date()), 1000);
onBeforeUnmount(() => clearInterval(bate));
const dois = (n: number) => String(n).padStart(2, "0");
const semana = computed(() => agora.value.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", ""));
const dia = computed(() => agora.value.toLocaleDateString("pt-BR", { day: "numeric", month: "short" }).replace(".", ""));
</script>

<template>
  <article class="hora placa" data-cartao>
    <b class="cheio">{{ dois(agora.getHours()) }}</b><i>:</i><b>{{ dois(agora.getMinutes()) }}</b>
    <p><span class="fraco">{{ semana }}</span><strong>{{ dia }}</strong></p>
  </article>
</template>

<style>
.hora { grid-area: hora; display: flex; align-items: center; padding: 0 18px 0 14px }
.hora b { width: 60px; height: 60px; display: grid; place-items: center; font: var(--peso-titulo) 30px var(--fonte-titulo); font-variant-numeric: tabular-nums }
.hora i { width: 18px; text-align: center; font: var(--peso-titulo) 30px var(--fonte-titulo) }
.hora p { flex: 1; text-align: right }
.hora p span { display: block }
.hora strong { font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.cheio { background: var(--ligado); color: var(--no-ligado); border-radius: var(--raio-capa); text-shadow: none }
</style>
