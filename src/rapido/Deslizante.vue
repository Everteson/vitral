<script setup lang="ts">
defineProps<{ valor: number; nome: string; apagado?: boolean }>();
defineEmits<{ mudar: [valor: number] }>();
</script>

<template>
  <input class="deslizante" :class="{ apagado }" type="range" min="0" max="100" :value="Math.round(valor * 100)" :aria-label="nome" :style="{ '--v': `${Math.round(valor * 100)}%` }" @input="$emit('mudar', +($event.target as HTMLInputElement).value / 100)" />
</template>

<style>
.deslizante { appearance: none; flex: 1; min-width: 0; height: 28px; margin: 0; background: none; cursor: pointer }
.deslizante::-webkit-slider-runnable-track { height: 6px; border-radius: var(--raio-chave); background: linear-gradient(90deg, var(--ligado) var(--v), var(--apagado) 0) }
.deslizante::-webkit-slider-thumb { appearance: none; width: 16px; height: 16px; margin-top: -5px; border-radius: var(--raio-botao); background: var(--ligado); box-shadow: 0 1px 4px #0006; transition: scale 0.15s }
.deslizante:active::-webkit-slider-thumb { scale: 1.15 }
.deslizante.apagado { opacity: 0.5 }
</style>
