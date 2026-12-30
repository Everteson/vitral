<script setup lang="ts">
// O menu do ícone do Vitral, na bandeja. Ele abre do lado do mouse e fecha ao clicar fora.
import { onBeforeUnmount, onMounted, ref } from "vue";
import { usarPainel } from "../cartoes";
import Icone, { type NomeIcone } from "../Icone.vue";
import { bandejaMenu } from "../ponte";

const raiz = ref<HTMLElement>();
usarPainel(raiz);
const linhas: { id: string; nome: string; icone: NomeIcone; separa?: boolean }[] = [
  { id: "acervo", nome: "Acervo", icone: "pasta" },
  { id: "pulso", nome: "Pulso", icone: "pulso" },
  { id: "dash", nome: "Dashboard", icone: "painel" },
  { id: "agenda", nome: "Agenda", icone: "agenda" },
  { id: "config", nome: "Configurações", icone: "engrenagem", separa: true },
  { id: "sair", nome: "Sair do Vitral", icone: "sair", separa: true },
];
function tecla(e: KeyboardEvent) {
  const passo = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
  if (!passo) return;
  e.preventDefault();
  const b = [...(raiz.value?.querySelectorAll("button") ?? [])], agora = b.indexOf(document.activeElement as HTMLButtonElement);
  b[agora < 0 ? (passo > 0 ? 0 : b.length - 1) : (agora + passo + b.length) % b.length]?.focus();
}
onMounted(() => addEventListener("keydown", tecla));
onBeforeUnmount(() => removeEventListener("keydown", tecla));
</script>

<template>
  <div ref="raiz" class="coluna" @contextmenu.prevent>
    <nav class="menu-bandeja placa" data-cartao role="menu" aria-label="Vitral">
      <button v-for="l in linhas" :key="l.id" role="menuitem" :class="{ separa: l.separa }" @click="bandejaMenu(l.id)"><Icone :nome="l.icone" /><span>{{ l.nome }}</span></button>
    </nav>
  </div>
</template>

<style>
.menu-bandeja { height: 100%; padding: 6px }
.menu-bandeja button { position: relative; display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; height: 34px; padding: 0 10px; border-radius: var(--raio-campo); background: none; box-shadow: none }
.menu-bandeja button:is(:hover, :focus-visible) { background: var(--botao-foco) }
.menu-bandeja .separa { margin-top: 9px }
.menu-bandeja .separa::before { content: ""; position: absolute; left: 6px; right: 6px; top: -5px; height: 1px; background: var(--separador) }
</style>
