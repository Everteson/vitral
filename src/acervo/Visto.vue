<script setup lang="ts">
// O conteúdo de um arquivo, do jeito que cada tipo pede. Usado pela espiada (Espaço).
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import IconeApp from "../IconeApp.vue";
import { acervoDetalhes, acervoVer, type Visto } from "../ponte";
import Miniatura from "./Miniatura.vue";
import { finalDe, inteiro, tamanho } from "./pasta";
import { comSenha } from "./senha";
import Tocador from "./Tocador.vue";
const props = defineProps<{ caminho: string; icone: string; /** Só está na nuvem: ler faria baixar. */ nuvem: boolean }>();
const emit = defineEmits<{ cheia: []; abrir: [] }>();
const nome = computed(() => props.caminho.slice(props.caminho.lastIndexOf("\\") + 1));
const visto = shallowRef<Visto | null>(null), erro = ref(""), falhou = ref(false), meio = shallowRef<HTMLMediaElement>(), tocador = ref<InstanceType<typeof Tocador>>(), sobre = shallowRef<[string, string][]>([]), baixar = ref(false);
let vez = 0, letra: FontFace | null = null;
const familia = ref("");
function soltar() { const m = meio.value; if (m) { m.pause(); m.removeAttribute("src"); m.load(); meio.value = undefined; } if (letra) { document.fonts.delete(letra); letra = null; } }
watch(() => [props.caminho, baixar.value] as const, async ([c], antes) => {
  const minha = ++vez;
  soltar();
  if (antes?.[0] !== c) baixar.value = false;
  if (props.nuvem && !baixar.value) { visto.value = null; erro.value = ""; return; }
  // Com a seta apertada, só o último é lido.
  await new Promise((r) => setTimeout(r, antes ? 70 : 0));
  if (minha !== vez) return;
  try {
    const v = await comSenha(c, () => acervoVer(c));
    if (minha !== vez) return;
    [visto.value, erro.value, falhou.value, sobre.value, escala.value] = [v, "", false, [], { z: 1, x: 0, y: 0 }];
    if (v.tipo === "fonte") { const f = new FontFace(`espiada-${minha}`, `url(${v.endereco})`); await f.load(); if (minha !== vez) return; document.fonts.add((letra = f)); familia.value = f.family; }
    if (v.tipo === "audio") sobre.value = await acervoDetalhes(c);
  } catch (e) { if (minha === vez) { visto.value = null; erro.value = e instanceof Error ? "Não deu para mostrar esse arquivo." : String(e); } }
}, { immediate: true });
onBeforeUnmount(() => { vez++; soltar(); });
async function comecar(e: Event) {
  const m = e.target as HTMLMediaElement;
  try { const [v, mudo] = JSON.parse(localStorage.getItem("acervo-volume") ?? "[0.8,false]"); m.volume = v; m.muted = mudo; } catch { /* fica no padrão */ }
  meio.value = m;
  await nextTick();
  void m.play().catch(() => 0);
}

// ---------- foto: roda do mouse aproxima, arrastar anda ----------
const escala = ref({ z: 1, x: 0, y: 0 });
function roda(e: WheelEvent) {
  const q = (e.currentTarget as HTMLElement).getBoundingClientRect(), a = escala.value, z = Math.max(1, Math.min(12, a.z * (e.deltaY < 0 ? 1.2 : 1 / 1.2))), px = e.clientX - q.x - q.width / 2, py = e.clientY - q.y - q.height / 2;
  escala.value = z === 1 ? { z: 1, x: 0, y: 0 } : { z, x: px - ((px - a.x) * z) / a.z, y: py - ((py - a.y) * z) / a.z };
}
function levar(e: PointerEvent) { if (e.buttons & 1 && escala.value.z > 1) escala.value = { ...escala.value, x: escala.value.x + e.movementX, y: escala.value.y + e.movementY }; }
/** O que tem num compactado, sem abrir. A última linha é a conta de tudo. */
const lista = computed(() => { const l = (visto.value?.texto ?? "").split("\n").map((x) => x.split("\t")), [n, t] = l.pop() ?? []; return { itens: l.filter((x) => x[1]), n: +n, tam: +t }; });
const dizem = (n: string) => sobre.value.find(([k]) => k === n)?.[1];
const titulo = computed(() => sobre.value[0]?.[0] && /t[ií]tulo/i.test(sobre.value[0][0]) ? sobre.value[0][1] : nome.value), quem = computed(() => sobre.value.filter(([k]) => /artista|álbum/i.test(k)).map(([, v]) => v).join(", "));
defineExpose({ trocar: () => tocador.value?.trocar(), pular: (s: number) => tocador.value?.pular(s), dizem });
</script>

<template>
  <div class="visto" :class="visto?.tipo">
    <div v-if="nuvem && !baixar" class="visto-nada"><IconeApp :id="icone" :tamanho="72" /><p>Este arquivo só está na nuvem.</p><button class="principal" @click="baixar = true">Baixar e ver</button></div>
    <div v-else-if="erro" class="visto-nada"><IconeApp :id="icone" :tamanho="72" /><p>{{ erro }}</p></div>
    <template v-else-if="visto">
      <div v-if="visto.tipo === 'imagem' && !falhou" class="visto-foto" :class="{ perto: escala.z > 1 }" @wheel.prevent="roda" @pointermove="levar" @dblclick="escala = { z: escala.z > 1 ? 1 : 2.5, x: 0, y: 0 }"><img :key="visto.endereco" :src="visto.endereco" :alt="nome" draggable="false" :style="{ transform: `translate(${escala.x}px, ${escala.y}px) scale(${escala.z})` }" @error="falhou = true" /></div>
      <div v-else-if="visto.tipo === 'video' && !falhou" class="visto-video"><video :key="visto.endereco" :src="visto.endereco" @loadedmetadata="comecar" @error="falhou = true" @click="tocador?.trocar()" @dblclick="emit('cheia')" /><Tocador v-if="meio" ref="tocador" :meio="meio" video @cheia="emit('cheia')" /></div>
      <div v-else-if="visto.tipo === 'audio' && !falhou" class="visto-som"><Miniatura :caminho="caminho" :marca="visto.data" :icone="icone" :lado="220" /><h3>{{ titulo }}</h3><p v-if="quem">{{ quem }}</p><audio :key="visto.endereco" :src="visto.endereco" @loadedmetadata="comecar" @error="falhou = true" /><Tocador v-if="meio" ref="tocador" :meio="meio" :video="false" /></div>
      <iframe v-else-if="visto.tipo === 'pdf'" :src="visto.endereco" :title="nome" />
      <pre v-else-if="visto.tipo === 'texto'" tabindex="0">{{ visto.texto }}<i v-if="visto.cortado">O resto não aparece aqui. Abra o arquivo para ver tudo.</i></pre>
      <div v-else-if="visto.tipo === 'fonte' && familia" class="visto-fonte" :style="{ fontFamily: familia }"><p>Aa</p><p>ABCDEFGHIJKLMNOPQRSTUVWXYZ</p><p>abcdefghijklmnopqrstuvwxyz</p><p>0123456789 ação, você, lã!?</p></div>
      <div v-else-if="visto.tipo === 'caixa'" class="visto-caixa" tabindex="0"><p>{{ inteiro(lista.n) }} {{ lista.n === 1 ? "arquivo" : "arquivos" }}, {{ tamanho(lista.tam) }} depois de extrair</p><ul><li v-for="[n, t] in lista.itens" :key="n"><span>{{ n }}</span><small>{{ tamanho(+t) }}</small></li><li v-if="lista.n > lista.itens.length"><small>e mais {{ inteiro(lista.n - lista.itens.length) }}</small></li></ul></div>
      <slot v-else-if="visto.tipo === 'pasta'" name="pasta" />
      <div v-else class="visto-nada"><Miniatura :caminho="caminho" :marca="visto.data" :icone="icone" :lado="falhou || !finalDe(nome) ? 160 : 420" /><p v-if="falhou">Esse formato não toca aqui dentro.</p><button @click="emit('abrir')">Abrir no programa</button></div>
    </template>
  </div>
</template>

<style>
.visto { position: relative; display: grid; min-width: 0; min-height: 0; height: 100%; overflow: hidden }
.visto > * { min-width: 0; min-height: 0 }
.visto-foto { display: grid; place-items: center; overflow: hidden }
.visto-foto.perto { cursor: grab }
.visto-foto img { max-width: 100%; max-height: 100%; min-height: 0; object-fit: contain; border-radius: calc(var(--raio-campo) / 2) }
.visto-video { display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 8px }
.visto-video video { width: 100%; height: 100%; min-height: 0; object-fit: contain; border-radius: calc(var(--raio-campo) / 2) }
.visto :is(.visto-som, .visto-nada) { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; padding: 0 24px; text-align: center }
.visto-som h3 { font: var(--peso-titulo) var(--letra-titulo)/24px var(--fonte-titulo); overflow-wrap: anywhere }
.visto-som p, .visto-nada p { color: var(--texto-2) }
.visto-som .tocador-acervo { max-width: 520px; margin-top: 8px }
.visto-nada button { width: auto; height: 32px; padding: 0 16px; border-radius: var(--raio-campo) }
.visto iframe { width: 100%; height: 100%; border: 0; border-radius: calc(var(--raio-campo) / 2); background: #fff }
.visto pre { margin: 0; padding: 14px 18px; overflow: auto; font: 13px/1.55 "Cascadia Code", Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; border-radius: var(--raio-campo); outline: 0; background: var(--campo); scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.visto pre i { display: block; margin-top: 14px; font-family: var(--fonte); color: var(--texto-2) }
.visto-caixa { display: flex; flex-direction: column; gap: 8px; overflow: hidden; outline: 0 }
.visto-caixa p { color: var(--texto-2) }
.visto-caixa ul { flex: 1; min-height: 0; margin: 0; padding: 8px 14px; overflow-y: auto; list-style: none; border-radius: var(--raio-campo); background: var(--campo); scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.visto-caixa li { display: flex; justify-content: space-between; gap: 16px; line-height: 26px }
.visto-caixa li span { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.visto-caixa li small { flex: none; color: var(--texto-2) }
.visto-fonte { display: grid; align-content: center; justify-items: center; gap: 14px; font-size: 26px; overflow: hidden }
.visto-fonte p:first-child { font-size: 110px; line-height: 1.1 }
</style>
