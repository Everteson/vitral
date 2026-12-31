<script setup lang="ts">
import { ref, shallowRef } from "vue";
import logoPixel from "./assets/logo-pixel.png";
import logoVidro from "./assets/logo-vidro.png";
import { usarPainel } from "./cartoes";
import { config } from "./config";
import Icone from "./Icone.vue";
import { configSecao, fecharJanela, ouvir, sair } from "./ponte";
import { secoes } from "./configuracoes/secoes";

const atual = shallowRef(secoes[0]);
const raiz = ref<HTMLElement>();
usarPainel(raiz);
// Quem abriu pode ter pedido uma parte.
const ir = async () => { const s = await configSecao().catch(() => null); atual.value = secoes.find((x) => x.id === s) ?? atual.value; };
void ir();
ouvir("config-secao", () => void ir());
</script>

<template>
  <div ref="raiz" class="config placa" data-cartao @contextmenu.prevent>
    <nav>
      <header data-tauri-drag-region><img :src="config.tema === 'pixel' ? logoPixel : logoVidro" alt="" width="24" height="24" />Vitral</header>
      <button v-for="s in secoes" :key="s.id" :class="{ atual: s === atual }" :aria-current="s === atual ? 'page' : undefined" @click="atual = s"><Icone :nome="s.icone" :tamanho="18" />{{ s.nome }}</button>
      <button class="sair" @click="sair"><Icone nome="sair" :tamanho="18" />Sair do Vitral</button>
    </nav>
    <main>
      <div class="puxar" data-tauri-drag-region />
      <button class="fechar" aria-label="Fechar" @click="fecharJanela"><Icone nome="fechar" /></button>
      <section><component :is="atual.tela" /></section>
    </main>
  </div>
</template>

<style>
.config { position: absolute; inset: 0; display: flex; overflow: hidden; border-radius: var(--raio-painel); --placa: var(--placa-cheia); font-size: var(--letra) }
.config nav { display: flex; flex-direction: column; flex: none; width: 172px; padding: 12px 10px; overflow-y: auto; scrollbar-width: none; border-right: 1px solid var(--separador) }
.config nav header { display: flex; align-items: center; gap: 8px; height: 34px; margin-bottom: 6px; padding: 0 8px; font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.config nav button { display: flex; flex: none; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 34px; margin-top: 2px; padding: 0 10px; border-radius: var(--raio-campo); background: none; color: var(--texto-2); box-shadow: none }
.config nav .sair { margin-top: auto }
.config nav button:hover { background: var(--campo) }
.config nav button.atual { background: var(--botao); color: var(--texto) }
.config main { position: relative; flex: 1; min-width: 0 }
.config nav header img { pointer-events: none }
.config .puxar { position: absolute; inset: 0 0 auto; height: 40px }
.config .fechar { position: absolute; top: 10px; right: 10px; z-index: 1 }
.config section { position: absolute; inset: 40px 0 0; padding: 0 18px 18px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.config h2 { margin-bottom: 10px; font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.config :is(button, input):focus-visible { outline: 2px solid var(--ligado); outline-offset: -2px }
</style>
