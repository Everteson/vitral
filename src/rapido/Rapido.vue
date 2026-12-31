<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import { config, mudar } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import { botoesLer, configAbrir, legendasMudar, luzMudar, paginaAbrir, painelAlternar, type Botoes } from "../ponte";
import Som from "./Som.vue";

const raiz = ref<HTMLElement>(), embaixo = location.hash.endsWith("-baixo");
usarPainel(raiz);

const estado = ref<Botoes>({ luzNoturna: null, legendas: false }), erro = ref("");
let pausa = 0;
async function ler() { if (performance.now() < pausa) return; const e = await botoesLer(); if (performance.now() >= pausa) estado.value = e; }
void esperar(ler());
const bate = window.setInterval(ler, 1500);
onBeforeUnmount(() => clearInterval(bate));

/** Muda na tela na hora e dá um tempo para o Windows acompanhar. */
async function trocar(qual: "luzNoturna" | "legendas", enviar: (ligar: boolean) => Promise<unknown>) {
  const ligar = !estado.value[qual];
  pausa = performance.now() + 3500;
  estado.value = { ...estado.value, [qual]: ligar };
  erro.value = "";
  await enviar(ligar).catch((e) => { erro.value = String(e); pausa = 0; void ler(); });
}

interface Botao { nome: string; icone: NomeIcone; ligado?: boolean; pagina?: boolean; tocar: () => unknown }
const botoes = computed<Botao[]>(() => [
  estado.value.luzNoturna === null
    ? { nome: "Luz noturna", icone: "luz", pagina: true, tocar: () => paginaAbrir("luz") }
    : { nome: "Luz noturna", icone: "luz", ligado: estado.value.luzNoturna, tocar: () => trocar("luzNoturna", luzMudar) },
  { nome: "Legendas ao vivo", icone: "legenda", ligado: estado.value.legendas, tocar: () => trocar("legendas", legendasMudar) },
  { nome: "Não perturbe", icone: "silencio", ligado: config.value.ilha.silencio, tocar: () => mudar({ ilha: { silencio: !config.value.ilha.silencio } }) },
  { nome: "Transmitir para uma tela", icone: "transmitir", pagina: true, tocar: () => paginaAbrir("transmitir") },
  { nome: "Energia", icone: "energia", pagina: true, tocar: () => painelAlternar("energia", embaixo) },
  { nome: "Acessibilidade", icone: "acessibilidade", pagina: true, tocar: () => paginaAbrir("acessibilidade") },
]);
</script>

<template>
  <div ref="raiz" class="coluna" :class="{ embaixo }" @contextmenu.prevent>
    <article class="botoes placa" data-cartao>
      <div v-for="b in botoes" :key="b.nome">
        <button :class="{ ligado: b.ligado }" :aria-label="b.nome" :aria-pressed="b.pagina ? undefined : !!b.ligado" @click="b.tocar"><Icone :nome="b.icone" :tamanho="20" /><Icone v-if="b.pagina" nome="direita" :tamanho="12" /></button>
        <span>{{ b.nome }}</span>
      </div>
      <p v-if="erro" class="fraco">{{ erro }}</p>
    </article>
    <Som />
    <article class="rodape placa" data-cartao>
      <button @click="paginaAbrir('proximidade')"><Icone nome="compartilhar" :tamanho="16" />Compartilhar por perto</button>
      <button aria-label="Configurações do Vitral" title="Configurações do Vitral" @click="configAbrir"><Icone nome="aparencia" :tamanho="16" /></button>
      <button aria-label="Configurações do Windows" title="Configurações do Windows" @click="paginaAbrir('configuracoes')"><Icone nome="engrenagem" :tamanho="18" /></button>
    </article>
  </div>
</template>

<style>
.botoes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px 8px; padding: 14px 12px 12px }
.botoes > div { display: grid; align-content: start; gap: 6px; text-align: center; font-size: var(--letra-2); line-height: 1.25 }
.botoes button { display: flex; align-items: center; justify-content: center; gap: 4px; width: 100%; height: 46px; border-radius: var(--raio-campo) }
.botoes button.ligado { background: var(--ligado); color: var(--no-ligado) }
.botoes > p { grid-column: 1 / -1 }
.rodape { display: flex; gap: 6px; padding: 8px }
.rodape button { flex: none; width: 34px; height: 34px; border-radius: var(--raio-campo); background: none }
.rodape button:first-child { display: flex; flex: 1; align-items: center; justify-content: flex-start; gap: 10px; width: auto; padding: 0 10px }
.rodape button:hover { background: var(--botao) }
</style>
