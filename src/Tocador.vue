<script setup lang="ts">
import Capa from "./Capa.vue";
import Icone from "./Icone.vue";
import Onda from "./Onda.vue";
import { tocar, type Musica } from "./ponte";

defineProps<{ musica: Musica; capa: string | null; posicao: number; progresso: number; ativa: boolean }>();
defineEmits<{ mover: [fracao: number] }>();
const tempo = (ms: number) => { const s = Math.floor(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
</script>

<template>
  <div class="tocador">
    <div class="capa"><Capa v-if="capa" :src="capa" :pontos="36" /></div>
    <div class="lado">
      <h1 :title="musica.titulo">{{ musica.titulo }}</h1>
      <p>{{ musica.artista }}</p>
      <Onda :ativa="ativa && musica.tocando" :progresso="progresso" :pode-mover="musica.podeMover" :semente="musica.titulo" @mover="$emit('mover', $event)" />
      <footer>
        <time>{{ tempo(posicao) }}</time>
        <button :disabled="!musica.podeVoltar" aria-label="Anterior" @click="tocar('voltar')"><Icone nome="voltar" /></button>
        <button class="principal" :aria-label="musica.tocando ? 'Pausar' : 'Tocar'" @click="tocar('alternar')"><Icone :nome="musica.tocando ? 'pausar' : 'tocar'" :tamanho="18" /></button>
        <button :disabled="!musica.podeAvancar" aria-label="Próxima" @click="tocar('avancar')"><Icone nome="avancar" /></button>
        <time>{{ tempo(musica.duracao) }}</time>
      </footer>
    </div>
  </div>
</template>

<style>
.tocador { display: flex; gap: 16px; height: 138px; padding: 14px }
.tocador .capa { flex: none; width: 110px; height: 110px; border-radius: var(--raio-capa); overflow: hidden; background: var(--botao) }
.tocador .capa .arte { width: 100%; height: 100% }
.tocador .lado { flex: 1; min-width: 0; display: flex; flex-direction: column }
.tocador :is(h1, p) { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.tocador h1 { font: 600 15px/20px var(--fonte) }
.tocador p { font-size: 12px; line-height: 16px; color: var(--texto-2) }
.tocador .onda { margin: 4px 0 }
.tocador footer { display: flex; align-items: center; justify-content: center; gap: 8px; margin-top: auto }
.tocador time { flex: 1; font-size: 12px; color: var(--texto-2); font-variant-numeric: tabular-nums }
.tocador time:last-child { text-align: right }
</style>
