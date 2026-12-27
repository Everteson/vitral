<script setup lang="ts">
import { computed } from "vue";
import { esperar } from "../cartoes";
import Icone from "../Icone.vue";
import { painelAlternar } from "../ponte";
import { carregar, chave, notas, quando } from "../agenda/notas";
void esperar(carregar());
const lista = computed(() => {
  const d = new Date(), hoje = chave(d), hora = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  return notas.value.filter((n) => n.dia > hoje || (n.dia === hoje && (!n.hora || n.hora >= hora))).slice(0, 2);
});
</script>

<template>
  <article class="proximas placa" data-cartao>
    <header><h1>Próximas notas</h1><button @click="painelAlternar('notas')">Abrir notas</button></header>
    <p v-for="n in lista" :key="n.id"><Icone nome="agenda" :tamanho="16" /><span>{{ n.texto }}</span><small>{{ quando(n) }}</small></p>
    <p v-if="!lista.length" class="fraco">Nada marcado.</p>
  </article>
</template>

<style>
.proximas { grid-area: proximas; padding: 10px 14px }
.proximas header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 2px }
.proximas header button { width: auto; padding: 0 10px; border-radius: var(--raio-campo) }
.proximas p { display: flex; align-items: center; gap: 10px; height: 26px }
.proximas p span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.proximas small { font-size: var(--letra-2); color: var(--texto-2) }
</style>
