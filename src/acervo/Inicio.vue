<script setup lang="ts">
// As duas telas que não são pasta: o Início, com o acesso rápido e os recentes do Windows, e Este PC, com os discos.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import Icone from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { acervoExecutar, acervoRecentes, type RecenteDoWindows } from "../ponte";
import { dizer, ir, novaAba, passo, PC, type Aba } from "./abas";
import { amigavel, discos, pastas, usado } from "./lugares";
import { eCaixa, finalDe, quando, tamanho } from "./pasta";
import { sobre, versao } from "./tarefas";
const props = defineProps<{ aba: Aba }>();
const emit = defineEmits<{ menu: [e: MouseEvent, caminho: string]; arquivo: [e: MouseEvent, caminho: string] }>();
const recentes = ref<RecenteDoWindows[]>([]), leu = ref(false);
async function ler() { recentes.value = await acervoRecentes().catch(() => recentes.value); leu.value = true; }
watch(versao, ler);
onMounted(() => { void ler(); addEventListener("focus", ler); }); onBeforeUnmount(() => removeEventListener("focus", ler));
function abrir(e: MouseEvent, c: string) { if (e.button === 1 || e.ctrlKey) void novaAba(c, null, false); else if (!e.button) void ir(props.aba, c); }
async function arquivo(c: string) { if (eCaixa(c)) return void ir(props.aba, c); const pasta = await acervoExecutar("abrir", c).catch((e) => { dizer(e); return null; }); if (pasta) void ir(props.aba, pasta); else setTimeout(ler, 1500); }
const pastaDe = (c: string) => amigavel(c.slice(0, c.lastIndexOf("\\")) || c);
</script>

<template>
  <div class="inicio-acervo">
    <template v-if="passo(aba).caminho === PC">
      <h2>Discos</h2>
      <div class="atalhos-acervo discos">
        <button v-for="l in discos()" :key="l.caminho" :class="{ solta: sobre === l.caminho }" :data-solta="l.caminho" @click="abrir($event, l.caminho)" @auxclick="abrir($event, l.caminho)" @contextmenu.prevent="emit('menu', $event, l.caminho)">
          <IconeApp :id="`exe:${l.caminho}`" :tamanho="40" /><span>{{ l.nome }}<template v-if="l.total"><i class="uso" :class="{ 'quase-cheio': usado(l) > 0.9 }"><b :style="{ width: `${usado(l) * 100}%` }" /></i><small>{{ tamanho(l.livre) }} livres de {{ tamanho(l.total) }}</small></template></span>
        </button>
      </div>
    </template>
    <template v-else>
      <h2>Acesso rápido</h2>
      <div class="atalhos-acervo"><button v-for="l in pastas()" :key="l.caminho" :class="{ solta: sobre === l.caminho }" :title="l.caminho" :data-solta="l.caminho" @click="abrir($event, l.caminho)" @auxclick="abrir($event, l.caminho)" @contextmenu.prevent="emit('menu', $event, l.caminho)"><IconeApp :id="`exe:${l.caminho}`" :tamanho="32" /><span>{{ l.nome }}<small>{{ pastaDe(l.caminho) }}</small></span><Icone v-if="l.tipo === 'fixa'" nome="fixar" :tamanho="12" /></button></div>
      <h2>Recentes</h2>
      <p v-if="leu && !recentes.length">Os arquivos que tu abrir aparecem aqui.</p>
      <button v-for="r in recentes" :key="r.caminho" class="recente-acervo" :title="r.caminho" @click="arquivo(r.caminho)" @contextmenu.prevent="emit('arquivo', $event, r.caminho)"><IconeApp :id="`tipo:${finalDe(r.nome)}`" :tamanho="22" /><span>{{ r.nome }}</span><small>{{ pastaDe(r.caminho) }}</small><time>{{ quando(r.quando) }}</time></button>
    </template>
  </div>
</template>

<style>
.inicio-acervo { height: 100%; padding: 4px 18px 18px; overflow: hidden auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.inicio-acervo h2 { padding: 12px 2px 8px; font: var(--peso-titulo) var(--letra-titulo)/22px var(--fonte-titulo) }
.inicio-acervo p { padding: 4px 2px; color: var(--texto-2) }
.atalhos-acervo { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 8px }
.atalhos-acervo.discos { grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)) }
.atalhos-acervo button { display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: auto; height: 56px; padding: 0 12px; border-radius: var(--raio-campo); background: var(--campo); text-align: left }
.atalhos-acervo.discos button { height: 78px }
.atalhos-acervo button:hover { background: var(--botao-foco) }
.atalhos-acervo button > span:not(.icone-de-app) { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.atalhos-acervo button > svg { flex: none; align-self: flex-start; margin-top: 10px; opacity: 0.55 }
.atalhos-acervo small { display: block; margin-top: 2px; overflow: hidden; font-size: var(--letra-2); text-overflow: ellipsis; color: var(--texto-2) }
.atalhos-acervo .uso { margin-top: 7px; height: 6px }
.atalhos-acervo .uso + small { margin-top: 5px }
.recente-acervo { display: grid; grid-template-columns: 22px minmax(0, 1.2fr) minmax(0, 1fr) 130px; align-items: center; justify-items: stretch; gap: 12px; width: 100%; height: 34px; padding: 0 10px; border-radius: calc(var(--raio-campo) / 2); background: none; box-shadow: none; text-align: left }
.recente-acervo:hover { background: var(--campo) }
.recente-acervo > :is(span:not(.icone-de-app), small) { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.recente-acervo :is(small, time) { font-size: var(--letra-2); color: var(--texto-2) }
.recente-acervo time { text-align: right }
</style>
