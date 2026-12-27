<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import { usarPainel } from "../cartoes";
import { usarMusica } from "../musica";
import { fecharJanela, ondaLigar } from "../ponte";
import Tocador from "../Tocador.vue";
import Acoes from "./Acoes.vue";
import Apps from "./Apps.vue";
import Ceu from "./Ceu.vue";
import Hora from "./Hora.vue";
import Links from "./Links.vue";
import Niveis from "./Niveis.vue";
import Perfil from "./Perfil.vue";
import Proximas from "./Proximas.vue";
import Sistema from "./Sistema.vue";

const raiz = ref<HTMLElement>();
const { musica, capa, posicao, progresso, temMusica, mover } = usarMusica();
usarPainel(raiz);
watch(() => !!musica.value?.tocando, (t) => void ondaLigar(t));
onBeforeUnmount(() => void ondaLigar(false));
</script>

<template>
  <div ref="raiz" class="dash" @click.self="fecharJanela" @contextmenu.prevent>
    <Perfil /><Hora /><Ceu /><Niveis /><Acoes /><Apps />
    <article class="som-dash placa" data-cartao>
      <Tocador v-if="temMusica" :musica="musica!" :capa="capa" :posicao="posicao" :progresso="progresso" ativa @mover="mover" />
      <p v-else class="fraco">Nada tocando.</p>
    </article>
    <Sistema /><Links /><Proximas />
  </div>
</template>

<style>
.dash { display: grid; gap: 10px; height: 100%; font-size: var(--letra); text-shadow: var(--sombra-texto); grid-template: "perfil hora niveis acoes" 88px "perfil ceu niveis acoes" 148px "apps som som sistema" 150px "apps links proximas proximas" 1fr / 200px 290px 100px 1fr }
.dash > .placa { position: relative; min-width: 0; min-height: 0; border-radius: var(--raio-painel); --placa: var(--placa-media) }
.dash .fraco { font-size: var(--letra-2); color: var(--texto-2) }
.dash :is(button, input):focus-visible { outline: 2px solid var(--ligado); outline-offset: -2px }
.som-dash { grid-area: som }
.som-dash .tocador { height: 100%; padding: 18px }
.som-dash > p { display: grid; place-items: center; height: 100% }
</style>
