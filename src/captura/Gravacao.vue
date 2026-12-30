<script setup lang="ts">
// A barra da gravação: começar, tempo, som, microfone, pausar, parar e descartar. Ela não aparece no vídeo (`captura/gravar.rs`).
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import Icone from "../Icone.vue";
import { gravacaoAgir, gravacaoLer, type Gravacao } from "../ponte";

const raiz = ref<HTMLElement>(), g = ref<Gravacao | null>(null), certeza = ref(false), erro = ref("");
usarPainel(raiz);
async function ler() { g.value = await gravacaoLer().catch(() => null); }
void esperar(ler());
const bate = window.setInterval(ler, 200);
let esquece = 0;
onBeforeUnmount(() => { clearInterval(bate); clearTimeout(esquece); });
const agir = (a: Parameters<typeof gravacaoAgir>[0]) => gravacaoAgir(a).then(ler, (e) => { erro.value = String(e); });
/** Descartar uma gravação andando não tem volta: pede o segundo clique. */
function descartar() {
  if (g.value?.fase !== "gravando" || certeza.value) return void agir("descartar");
  certeza.value = true; clearTimeout(esquece); esquece = window.setTimeout(() => (certeza.value = false), 3000);
}
const tempo = computed(() => { const s = Math.floor((g.value?.tempo ?? 0) / 1000), h = Math.floor(s / 3600), d = (n: number) => String(n).padStart(2, "0"); return `${h ? `${h}:` : ""}${h ? d(Math.floor(s / 60) % 60) : Math.floor(s / 60)}:${d(s % 60)}`; });
</script>

<template>
  <div ref="raiz" class="barra-gravacao placa" data-cartao @contextmenu.prevent>
    <template v-if="g">
      <button v-if="g.fase === 'pronta'" class="comecar" @click="agir('iniciar')"><Icone nome="gravar" :tamanho="16" />Gravar</button>
      <b v-else-if="g.fase === 'contando'" class="conta">{{ g.faltam }}</b>
      <button v-else class="comecar" :disabled="g.fase === 'salvando'" title="Parar e salvar" @click="agir('parar')"><Icone nome="parar" :tamanho="16" />{{ g.fase === "salvando" ? "Salvando" : "Parar" }}</button>
      <span class="tempo" :class="{ parada: g.pausada }"><i v-if="g.fase === 'gravando'" /><template v-if="erro">{{ erro }}</template><template v-else-if="g.fase === 'pronta' || g.fase === 'contando'">{{ g.largura }} × {{ g.altura }}</template><template v-else>{{ tempo }}</template></span>
      <button :aria-pressed="g.som" :disabled="g.fase === 'salvando'" aria-label="Som do PC" :title="g.som ? 'O som do PC está sendo gravado' : 'Sem o som do PC'" @click="agir('som')"><Icone :nome="g.som ? 'volume' : 'mudo'" :tamanho="17" /></button>
      <button :aria-pressed="g.mic" :disabled="g.fase === 'salvando'" :class="{ falta: g.mic && g.semMic }" aria-label="Microfone" :title="g.mic ? (g.semMic ? 'O microfone não abriu' : 'O microfone está sendo gravado') : 'Sem o microfone'" @click="agir('mic')"><Icone :nome="g.mic ? 'mic' : 'micMudo'" :tamanho="17" /></button>
      <button v-if="g.fase === 'gravando'" :aria-label="g.pausada ? 'Continuar' : 'Pausar'" :title="g.pausada ? 'Continuar' : 'Pausar'" @click="agir('pausar')"><Icone :nome="g.pausada ? 'tocar' : 'pausar'" :tamanho="17" /></button>
      <button :class="{ certeza }" :disabled="g.fase === 'salvando'" :aria-label="g.fase === 'gravando' ? 'Descartar' : 'Cancelar'" :title="certeza ? 'Clique de novo para jogar fora' : g.fase === 'gravando' ? 'Descartar' : 'Cancelar'" @click="descartar"><Icone :nome="g.fase === 'gravando' ? 'lixeira' : 'fechar'" :tamanho="g.fase === 'gravando' ? 17 : 13" /></button>
    </template>
  </div>
</template>

<style>
.barra-gravacao { position: absolute; inset: 0; display: flex; align-items: center; gap: 6px; padding: 0 12px; font-size: var(--letra) }
.barra-gravacao button { flex: none; width: 38px; height: 38px; border-radius: var(--raio-campo); background: none }
.barra-gravacao button:hover { background: var(--botao-foco) }
.barra-gravacao [aria-pressed="true"] { background: var(--botao) }
.barra-gravacao [aria-pressed="false"] { opacity: 0.6 }
.barra-gravacao .falta { color: var(--alerta); opacity: 1 }
.barra-gravacao .certeza, .barra-gravacao .certeza:hover { background: #e5484d; color: #fff }
.barra-gravacao .comecar { display: flex; align-items: center; justify-content: center; gap: 8px; width: auto; min-width: 108px; padding: 0 14px; font-weight: 600; background: #e5484d; color: #fff; text-shadow: none }
.barra-gravacao .comecar:hover { background: #ec5d62 }
.barra-gravacao .conta { display: grid; place-items: center; min-width: 108px; font-size: 24px; font-variant-numeric: tabular-nums }
.barra-gravacao .tempo { display: flex; flex: 1; align-items: center; gap: 8px; min-width: 0; padding: 0 8px; overflow: hidden; white-space: nowrap; font-variant-numeric: tabular-nums }
.barra-gravacao .tempo i { flex: none; width: 9px; height: 9px; border-radius: 50%; background: #e5484d; animation: gravando 1.4s ease-in-out infinite }
.barra-gravacao .parada { color: var(--texto-2) }
.barra-gravacao .parada i { background: var(--texto-2); animation: none }
@keyframes gravando { 50% { opacity: 0.25 } }
@media (prefers-reduced-motion: reduce) { .barra-gravacao .tempo i { animation: none } }
</style>
