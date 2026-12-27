<script setup lang="ts">
import Icone, { type NomeIcone } from "../Icone.vue";
import { dashAbrir } from "../ponte";
const acoes: { nome: string; icone: NomeIcone; alvo: string }[] = [
  { nome: "Capturar tela", icone: "captura", alvo: "captura" },
  { nome: "Downloads", icone: "baixar", alvo: "downloads" },
  { nome: "Terminal", icone: "terminal", alvo: "terminal" },
  { nome: "Calculadora", icone: "calculadora", alvo: "calculadora" },
  { nome: "Gerenciador", icone: "grafico", alvo: "tarefas" },
  { nome: "Lixeira", icone: "lixeira", alvo: "lixeira" },
];
</script>

<template>
  <article class="acoes placa" data-cartao>
    <h1>Ações rápidas</h1>
    <button v-for="a in acoes" :key="a.alvo" @click="dashAbrir('acao', a.alvo)"><Icone :nome="a.icone" :tamanho="20" /><span>{{ a.nome }}</span></button>
  </article>
</template>

<style>
.acoes { grid-area: acoes; display: grid; grid-template: auto repeat(3, 1fr) / 1fr 1fr; gap: 8px; padding: 14px }
.acoes h1, .proximas h1 { font: var(--peso-titulo) var(--letra-titulo) var(--fonte-titulo) }
.acoes h1 { grid-column: 1 / -1; padding: 0 4px }
.acoes button { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 100%; padding: 0 12px; border-radius: var(--raio-campo); background: var(--campo) }
.acoes button:hover { background: var(--botao-foco) }
.acoes span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
</style>
