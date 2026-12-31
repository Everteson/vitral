<script setup lang="ts">
import { onBeforeUnmount, watch } from "vue";
import Capa from "../Capa.vue";
import type { Widget } from "../config";
import Icone from "../Icone.vue";
import { usarMusica } from "../musica";
import { ondaLigar, tocar } from "../ponte";
import Tocador from "../Tocador.vue";
import { vivo } from "./vivo";
const props = defineProps<{ w: Widget }>();
const { musica, capa, posicao, progresso, temMusica, mover } = usarMusica();
/** Ouvir o som custa: só com a onda na tela, tocando e à vista. */
watch(() => props.w.tam !== "p" && vivo.value && !!musica.value?.tocando, (l) => void ondaLigar(l), { immediate: true });
onBeforeUnmount(() => void ondaLigar(false));
</script>

<template>
  <div class="w-musica">
    <template v-if="temMusica">
      <div v-if="w.tam === 'p'" class="so-capa"><Capa v-if="capa" :src="capa" :pontos="40" /><button :aria-label="musica!.tocando ? 'Pausar' : 'Tocar'" :title="`${musica!.titulo}\n${musica!.artista}`" @click="tocar('alternar')"><Icone :nome="musica!.tocando ? 'pausar' : 'tocar'" :tamanho="22" /></button></div>
      <template v-else><div v-if="w.tam === 'g'" class="grande"><Capa v-if="capa" :src="capa" :pontos="40" /></div><Tocador :musica="musica!" :capa="w.tam === 'g' ? null : capa" :posicao="posicao" :progresso="progresso" :ativa="vivo" @mover="mover" /></template>
    </template>
    <p v-else class="vazio"><Icone nome="tocar" :tamanho="22" />Nada tocando</p>
  </div>
</template>

<style>
.w-musica { height: 100% }
.w-musica .tocador { height: 100%; align-items: center }
.w-musica .tocador .lado { height: 122px }
.w-musica .so-capa { position: relative; height: 100%; display: grid; place-items: center }
.w-musica .so-capa .arte { position: absolute; inset: 10px; width: auto; height: auto; border-radius: var(--raio-capa); overflow: hidden }
.w-musica .so-capa button { position: relative; width: 52px; height: 52px; background: #0008; color: #fff; border-radius: var(--raio-botao) }
.w-musica .so-capa button:hover { background: #000b }
.tam-g .w-musica { display: flex; flex-direction: column; padding: 14px 14px 4px }
.tam-g .w-musica .grande { flex: 1; min-height: 0; aspect-ratio: 1; align-self: center; border-radius: var(--raio-capa); overflow: hidden; background: var(--botao) }
.tam-g .w-musica .grande .arte { width: 100%; height: 100% }
.tam-g .w-musica .tocador { flex: none; height: 134px; padding: 8px 4px }
.tam-g .w-musica .tocador .capa { display: none }
</style>
