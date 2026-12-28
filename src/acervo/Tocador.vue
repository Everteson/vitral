<script setup lang="ts">
// Os botões de vídeo e música da espiada. Quem toca é o próprio navegador embutido.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "../Icone.vue";
const props = defineProps<{ meio: HTMLMediaElement; video: boolean }>();
const emit = defineEmits<{ cheia: [] }>();
const tocando = ref(!props.meio.paused), agora = ref(0), total = ref(0), volume = ref(props.meio.volume), mudo = ref(props.meio.muted);
const hora = (s: number) => { const n = Math.floor(s || 0), h = Math.floor(n / 3600), m = Math.floor(n / 60) % 60; return `${h ? `${h}:${String(m).padStart(2, "0")}` : m}:${String(n % 60).padStart(2, "0")}`; };
const ler = () => { const m = props.meio; tocando.value = !m.paused; agora.value = m.currentTime; total.value = Number.isFinite(m.duration) ? m.duration : 0; volume.value = m.volume; mudo.value = m.muted; };
const eventos = ["play", "pause", "timeupdate", "durationchange", "volumechange", "seeked", "ended"] as const;
onMounted(() => { eventos.forEach((e) => props.meio.addEventListener(e, ler)); ler(); }); onBeforeUnmount(() => eventos.forEach((e) => props.meio.removeEventListener(e, ler)));
// O volume escolhido vale para o próximo.
watch([volume, mudo], ([v, m]) => localStorage.setItem("acervo-volume", JSON.stringify([v, m])));
const trocar = () => { const m = props.meio; if (m.paused) void m.play(); else m.pause(); };
const pular = (s: number) => { props.meio.currentTime = Math.max(0, Math.min(total.value, props.meio.currentTime + s)); };
const mudarVolume = (v: number) => { props.meio.volume = v; props.meio.muted = !v; };
defineExpose({ trocar, pular });
</script>

<template>
  <div class="tocador-acervo" @click.stop @pointerdown.stop @dblclick.stop>
    <button :aria-label="tocando ? 'Pausar' : 'Tocar'" @click="trocar"><Icone :nome="tocando ? 'pausar' : 'tocar'" :tamanho="18" /></button>
    <time>{{ hora(agora) }}</time>
    <input type="range" aria-label="Posição" min="0" :max="total || 1" step="0.05" :value="agora" :style="{ '--parte': `${total ? (agora / total) * 100 : 0}%` }" @input="meio.currentTime = +($event.target as HTMLInputElement).value" />
    <time>{{ hora(total) }}</time>
    <button :aria-label="mudo ? 'Ligar o som' : 'Tirar o som'" @click="meio.muted = !meio.muted"><Icone :nome="mudo || !volume ? 'mudo' : 'volume'" :tamanho="16" /></button>
    <input class="volume" type="range" aria-label="Volume" min="0" max="1" step="0.01" :value="mudo ? 0 : volume" :style="{ '--parte': `${mudo ? 0 : volume * 100}%` }" @input="mudarVolume(+($event.target as HTMLInputElement).value)" />
    <button v-if="video" aria-label="Tela cheia" title="Tela cheia (F)" @click="emit('cheia')"><Icone nome="telaCheia" :tamanho="16" /></button>
  </div>
</template>

<style>
.tocador-acervo { display: flex; align-items: center; gap: 10px; width: 100%; padding: 6px 12px; border-radius: var(--raio-campo); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador) }
.tocador-acervo button { flex: none; width: 30px; height: 30px; background: none; box-shadow: none }
.tocador-acervo button:hover { background: var(--botao-foco) }
.tocador-acervo time { flex: none; font-size: var(--letra-2); font-variant-numeric: tabular-nums; color: var(--texto-2) }
.tocador-acervo input { flex: 1; min-width: 0; height: 18px; margin: 0; appearance: none; background: none; cursor: pointer }
.tocador-acervo input.volume { flex: 0 0 74px }
.tocador-acervo input::-webkit-slider-runnable-track { height: 5px; border-radius: var(--raio-chave); background: linear-gradient(to right, var(--ligado) var(--parte), var(--apagado) var(--parte)) }
.tocador-acervo input::-webkit-slider-thumb { width: 13px; height: 13px; margin-top: -4px; appearance: none; border-radius: var(--raio-chave); background: var(--ligado) }
</style>
