<script setup lang="ts">
import { ref } from "vue";
import { esperar } from "../cartoes";
import { config } from "../config";
import { opcoesEnergia } from "../energia";
import Icone from "../Icone.vue";
import { configAbrir, dashAbrir, perfilLer, type Perfil } from "../ponte";

const perfil = ref<Perfil | null>(null), energia = ref(false);
void esperar(perfilLer().then((p) => (perfil.value = p)));
function ligado(ms: number) {
  const m = Math.floor(ms / 60000), h = Math.floor(m / 60);
  return h >= 48 ? `Ligado há ${Math.floor(h / 24)} dias` : h ? `Ligado há ${h} h ${m % 60} min` : `Ligado há ${m} min`;
}
</script>

<template>
  <article class="perfil placa" data-cartao>
    <template v-if="!energia">
      <img v-if="perfil?.foto" :src="perfil.foto" alt="" /><span v-else class="inicial">{{ (config.dash.nome || perfil?.nome || "?").charAt(0).toUpperCase() }}</span>
      <strong>{{ config.dash.nome || perfil?.nome }}</strong>
      <p v-if="perfil" class="fraco">{{ ligado(perfil.ligadoMs) }}</p>
      <div>
        <button aria-label="Bloquear" title="Bloquear" @click="dashAbrir('energia', 'bloquear')"><Icone nome="cadeado" /></button>
        <button aria-label="Energia" title="Suspender, reiniciar ou desligar" @click="energia = true"><Icone nome="sair" /></button>
        <button aria-label="Configurações do Vitral" title="Configurações do Vitral" @click="configAbrir"><Icone nome="engrenagem" /></button>
      </div>
    </template>
    <ul v-else>
      <li v-for="o in opcoesEnergia" :key="o.acao"><button class="linha-dash" @click="dashAbrir('energia', o.acao)"><Icone :nome="o.icone" :tamanho="18" />{{ o.nome }}</button></li>
      <li><button class="linha-dash" @click="energia = false"><Icone nome="esquerda" :tamanho="18" />Voltar</button></li>
    </ul>
  </article>
</template>

<style>
.perfil { grid-area: perfil; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 14px }
.perfil > :is(img, .inicial) { width: 88px; height: 88px; margin-bottom: 10px; border-radius: var(--raio-capa); object-fit: cover }
.perfil .inicial { display: grid; place-items: center; font: var(--peso-titulo) 40px var(--fonte-titulo); background: var(--botao) }
.perfil strong { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.perfil > div { display: flex; gap: 8px; margin-top: 12px }
.perfil > div button { width: 34px; height: 34px }
.perfil ul { width: 100%; margin: 0; padding: 0; list-style: none }
</style>
