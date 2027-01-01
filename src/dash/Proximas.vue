<script setup lang="ts">
import { computed } from "vue";
import { esperar } from "../cartoes";
import Icone from "../Icone.vue";
import { painelAlternar } from "../ponte";
import { carregar, corDe, dica, eventos, notas, olhar, proximos, quando, seguir } from "../agenda/notas";
seguir(); void esperar(carregar()); olhar();
const lista = computed(() => proximos(notas.value, eventos.value, new Date(), 2));
</script>

<template>
  <article class="proximas placa" data-cartao>
    <header><h1>{{ eventos.length ? "Próximos" : "Próximas notas" }}</h1><button @click="painelAlternar('notas')">Abrir notas</button></header>
    <p v-for="n in lista" :key="n.chave" :title="dica(n)"><i v-if="n.evento" class="da-agenda" :style="{ background: corDe(n.evento.cor) }" /><Icone v-else nome="agenda" :tamanho="16" /><span>{{ n.texto }}</span><small>{{ quando(n) }}</small></p>
    <p v-if="!lista.length" class="fraco">Nada marcado.</p>
  </article>
</template>

<style>
.proximas { grid-area: proximas; padding: 10px 14px }
.proximas header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 2px }
.proximas header button { width: auto; padding: 0 10px; border-radius: var(--raio-campo) }
.proximas p { display: flex; align-items: center; gap: 10px; height: 26px }
.proximas p span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.proximas .da-agenda { margin: 0 6.5px }
.proximas small { font-size: var(--letra-2); color: var(--texto-2) }
</style>
