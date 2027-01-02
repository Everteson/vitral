<script setup lang="ts">
// A tela de descanso. O papel de parede é outra janela, embaixo desta; aqui ficam a hora e os cartões. Quem percebe a pessoa é o Rust (`descanso.rs`).
import { computed, ref } from "vue";
import { carregar, eventos, notas, proximos, quando } from "../agenda/notas";
import Capa from "../Capa.vue";
import { usarPainel } from "../cartoes";
import { descrever, iconeDoClima, lerClima, type Clima } from "../clima";
import { config } from "../config";
import Icone from "../Icone.vue";
import { usarMusica } from "../musica";
import { usarMinuto } from "../widgets/vivo";

const raiz = ref<HTMLElement>(), agora = usarMinuto(), c = computed(() => config.value.descanso);
usarPainel(raiz);
const hora = computed(() => agora.value.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })), dia = computed(() => agora.value.toLocaleDateString("pt-BR", { weekday: "long", day: "numeric", month: "long" }));
const clima = ref<Clima | null>(null);
if (c.value.clima) void lerClima().then((v) => (clima.value = v), () => 0);
void carregar();
const proximo = computed(() => (c.value.proximo ? proximos(notas.value, eventos.value, agora.value, 1)[0] : undefined));
const { musica, capa, temMusica } = usarMusica();
</script>

<template>
  <main ref="raiz" class="descanso">
    <header><time>{{ hora }}</time><p>{{ dia }}</p></header>
    <footer>
      <article v-if="clima" class="placa" data-cartao><Icone :nome="iconeDoClima(clima.codigo, clima.dia)" :tamanho="34" /><div><strong>{{ clima.graus }}°</strong><p>{{ descrever(clima.codigo) }}</p></div></article>
      <article v-if="proximo" class="placa" data-cartao><Icone nome="agenda" :tamanho="26" /><div><b>{{ proximo.texto }}</b><p>{{ quando(proximo) }}</p></div></article>
      <article v-if="c.musica && temMusica && musica!.tocando" class="placa" data-cartao><span v-if="capa" class="capinha"><Capa :src="capa" :pontos="40" /></span><div><b>{{ musica!.titulo }}</b><p>{{ musica!.artista }}</p></div></article>
    </footer>
  </main>
</template>

<style>
.descanso { display: flex; flex-direction: column; justify-content: space-between; align-items: center; height: 100%; padding: 9vh 24px 11vh; cursor: none; text-shadow: 0 2px 22px #0008 }
.descanso * { cursor: none }
.descanso header { text-align: center }
.descanso header time { display: block; font: var(--peso-titulo) clamp(84px, 16vh, 190px)/0.95 var(--fonte-titulo); letter-spacing: -0.03em; font-variant-numeric: tabular-nums }
[data-base="pixel"] .descanso header time { letter-spacing: 0; text-shadow: 5px 5px 0 #15112e }
.descanso header p { margin-top: 10px; font-size: calc(var(--letra-titulo) + 5px); color: var(--texto-2) }
.descanso footer { display: flex; flex-wrap: wrap; justify-content: center; gap: 14px; min-height: 84px }
.descanso .placa { position: relative; display: flex; align-items: center; gap: 14px; max-width: 340px; min-height: 84px; padding: 12px 20px; border-radius: var(--raio-painel); text-shadow: var(--sombra-texto) }
.descanso .placa div { min-width: 0 }
.descanso .placa :is(b, p) { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.descanso .placa b { font-size: var(--letra-titulo); font-weight: 600 }
.descanso .placa p { color: var(--texto-2) }
.descanso .placa strong { font: var(--peso-titulo) 32px/1.1 var(--fonte-titulo) }
.descanso .capinha { flex: none; width: 58px; height: 58px; overflow: hidden; border-radius: var(--raio-capa) }
.descanso .capinha > * { width: 100%; height: 100% }
</style>
