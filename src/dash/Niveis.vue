<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar } from "../cartoes";
import { brilhoLer, brilhoMudar, somLer, somMudar, type Monitor } from "../ponte";
import { suave } from "../suave";
import Bloco from "./Bloco.vue";

const volume = ref<number | null>(null), mudo = ref(false);
const monitores = ref<Monitor[]>(JSON.parse(localStorage.getItem("monitores") ?? "[]"));
let mexeu = -Infinity;
async function ler() {
  if (performance.now() - mexeu < 900) return;
  const s = await somLer().catch(() => null);
  if (performance.now() - mexeu >= 900) { volume.value = s?.volume ?? null; mudo.value = !!s?.mudo; }
}
void esperar(ler());
const brilhos = brilhoLer().then((m) => { monitores.value = m; localStorage.setItem("monitores", JSON.stringify(m)); });
if (!monitores.value.length) void esperar(brilhos);
const bate = window.setInterval(ler, 1000);
onBeforeUnmount(() => clearInterval(bate));

const mandarVolume = suave((v: number) => somMudar({ volume: v, mudo: false }));
const mandarBrilho = suave(async (v: number) => { for (const m of monitores.value) await brilhoMudar(m.id, v); });
const brilho = computed(() => (monitores.value.length ? monitores.value.reduce((s, m) => s + m.brilho, 0) / monitores.value.length : null));
function mudarVolume(v: number) { mexeu = performance.now(); volume.value = v; mudo.value = false; void mandarVolume(v); }
/** Aqui os monitores andam juntos; um por um é no painel rápido. */
function mudarBrilho(v: number) { monitores.value.forEach((m) => (m.brilho = v)); void mandarBrilho(v); }
</script>

<template>
  <article class="niveis placa" data-cartao>
    <Bloco v-if="volume !== null" nome="Volume" :icone="mudo ? 'mudo' : 'volume'" :valor="mudo ? 0 : volume" @mudar="mudarVolume" />
    <Bloco v-if="brilho !== null" nome="Brilho dos monitores" icone="sol" :valor="brilho" @mudar="mudarBrilho" />
  </article>
</template>

<style>
.niveis { grid-area: niveis; display: flex; gap: 8px; padding: 12px }
</style>
