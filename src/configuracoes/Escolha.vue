<script setup lang="ts" generic="T extends string">
// Uma opção entre poucas, todas à vista.
defineProps<{ nome: string; sobre?: string; valor: T; opcoes: { id: T; nome: string }[] }>();
defineEmits<{ trocar: [valor: T] }>();
</script>

<template>
  <div class="linha-opcao escolha" role="radiogroup" :aria-label="nome">
    <span><b>{{ nome }}</b><small v-if="sobre">{{ sobre }}</small></span>
    <div><button v-for="o in opcoes" :key="o.id" role="radio" :aria-checked="o.id === valor" @click="$emit('trocar', o.id)">{{ o.nome }}</button></div>
  </div>
</template>

<style>
.linha-opcao.escolha { display: block }
.escolha + .fontes + .linha-opcao { margin-top: 6px }
.escolha > div { display: flex; gap: 4px; margin-top: 8px }
.escolha button { flex: 1; width: auto; height: 32px; padding: 0 8px; border-radius: calc(var(--raio-campo) - 2px) }
.escolha [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
</style>
