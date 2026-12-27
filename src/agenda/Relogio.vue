<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import Icone from "../Icone.vue";
import { chave, maiuscula, notas, quando } from "./notas";

const agora = ref(new Date());
const bate = window.setInterval(() => (agora.value = new Date()), 1000);
onBeforeUnmount(() => clearInterval(bate));

const h = computed(() => agora.value.getHours());
const saudacao = computed(() => (h.value < 5 ? "Boa madrugada" : h.value < 12 ? "Bom dia" : h.value < 18 ? "Boa tarde" : "Boa noite"));
const hora = computed(() => agora.value.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }));
const data = computed(() => maiuscula(agora.value.toLocaleDateString("pt-BR", { weekday: "long", day: "numeric", month: "long" })));
const giro = computed(() => { const s = agora.value.getSeconds(), m = agora.value.getMinutes() + s / 60; return { h: (h.value % 12) * 30 + m / 2, m: m * 6, s: s * 6 }; });

/** A próxima nota de hoje em diante; as de hoje com hora já passada não contam. */
const proxima = computed(() => {
  const hoje = chave(agora.value);
  const n = notas.value.find((n) => n.dia > hoje || (n.dia === hoje && (!n.hora || n.hora >= hora.value)));
  return n ? { texto: n.texto, quando: quando(n) } : null;
});
</script>

<template>
  <article class="relogio placa" data-cartao>
    <div>
      <p class="fraco">{{ saudacao }}</p>
      <strong>{{ hora }}</strong>
      <p>{{ data }}</p>
    </div>
    <svg class="ponteiros" viewBox="-50 -50 100 100" width="92" height="92" aria-hidden="true">
      <circle r="48" class="fundo" />
      <rect v-for="i in 12" :key="i" x="-1" y="-44" width="2" :height="i % 3 ? 4 : 8" :transform="`rotate(${i * 30})`" class="marca" />
      <rect x="-2" y="-24" width="4" height="28" rx="2" :transform="`rotate(${giro.h})`" />
      <rect x="-1.5" y="-36" width="3" height="40" rx="1.5" :transform="`rotate(${giro.m})`" />
      <rect x="-0.75" y="-40" width="1.5" height="48" :transform="`rotate(${giro.s})`" class="segundo" />
      <circle r="3" />
    </svg>
    <footer v-if="proxima"><Icone nome="agenda" :tamanho="16" /><span>{{ proxima.texto }}</span><small>{{ proxima.quando }}</small></footer>
  </article>
</template>

<style>
.relogio { display: flex; flex-wrap: wrap; justify-content: space-between; padding: 14px 16px }
.relogio strong { display: block; font: var(--peso-titulo) 40px/46px var(--fonte-titulo); font-variant-numeric: tabular-nums; letter-spacing: -0.01em }
.ponteiros .fundo { fill: var(--campo) }
.ponteiros .marca { fill: var(--texto-2) }
.ponteiros .segundo { fill: var(--alerta) }
.relogio footer { display: flex; align-items: center; gap: 8px; width: 100%; margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--separador) }
.relogio footer span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
</style>
