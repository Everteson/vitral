<script setup lang="ts">
// Uma opção: nome, explicação e o controle à direita. Com `ligada`, o controle é uma chave.
defineProps<{ nome: string; sobre?: string; ligada?: boolean; chave?: boolean }>();
defineEmits<{ trocar: [ligada: boolean] }>();
</script>

<template>
  <component :is="chave ? 'label' : 'div'" class="linha-opcao">
    <span><b>{{ nome }}</b><small v-if="sobre">{{ sobre }}</small></span>
    <input v-if="chave" type="checkbox" role="switch" :checked="ligada" @change="$emit('trocar', ($event.target as HTMLInputElement).checked)" />
    <slot />
  </component>
</template>

<style>
.linha-opcao { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-height: 52px; padding: 8px 12px; background: var(--campo); border-radius: var(--raio-campo) }
.linha-opcao + .linha-opcao { margin-top: 6px }
.linha-opcao b { display: block; font-weight: 500 }
.linha-opcao small { display: block; font-size: var(--letra-2); color: var(--texto-2) }
[role="switch"] { appearance: none; flex: none; position: relative; width: 38px; height: 22px; margin: 0; border-radius: var(--raio-chave); background: var(--apagado); cursor: pointer; transition: background 0.18s }
[role="switch"]::before { content: ""; position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: inherit; background: var(--texto); transition: translate 0.22s var(--curva), background 0.18s }
[role="switch"]:checked { background: var(--ligado) }
[role="switch"]:checked::before { translate: 16px 0; background: var(--no-ligado) }
</style>
