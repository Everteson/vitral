<script setup lang="ts">
import { LIXEIRA, PC, REDE } from "./abas";
import { discos, nuvens, pastas, usado } from "./lugares";
import { tamanho } from "./pasta";
import Ramo from "./Ramo.vue";
const emit = defineEmits<{ menu: [e: MouseEvent, caminho: string] }>();
const menu = (e: MouseEvent, c: string) => emit("menu", e, c);
</script>

<template>
  <nav class="lateral-acervo" aria-label="Lugares">
    <Ramo caminho="" nome="Início" icone="casa" dica="Acesso rápido e recentes" @menu="menu" />
    <Ramo v-for="l in nuvens()" :key="l.caminho" :caminho="l.caminho" :nome="l.nome" :app="`exe:${l.caminho}`" abre @menu="menu" />
    <hr />
    <Ramo v-for="l in pastas()" :key="l.caminho" :caminho="l.caminho" :nome="l.nome" :app="`exe:${l.caminho}`" :fixa="l.tipo === 'fixa'" @menu="menu" />
    <hr />
    <Ramo :caminho="PC" nome="Este PC" icone="monitor" dica="Discos" abre proprio @menu="menu">
      <Ramo v-for="l in discos()" :key="l.caminho" :caminho="l.caminho" :nome="l.nome" :app="`exe:${l.caminho}`" :nivel="1" abre :uso="l.total ? usado(l) : undefined" :dica="l.total ? `${tamanho(l.livre)} livres de ${tamanho(l.total)}` : l.caminho" @menu="menu" />
    </Ramo>
    <hr />
    <Ramo :caminho="REDE" nome="Rede" icone="cabo" dica="Os outros PCs da rede" @menu="menu" /><Ramo :caminho="LIXEIRA" nome="Lixeira" icone="lixeira" dica="O que foi apagado" @menu="menu" />
  </nav>
</template>

<style>
.lateral-acervo { display: flex; flex-direction: column; gap: 1px; min-height: 0; padding: 4px 8px 10px; overflow: hidden auto; border-right: 1px solid var(--separador); scrollbar-width: none }
.lateral-acervo hr { flex: none; width: calc(100% - 20px); height: 1px; margin: 5px 10px; border: 0; background: var(--separador) }
.lateral-acervo .ramo { position: relative; flex: none }
.lateral-acervo .lugar { display: flex; align-items: center; justify-content: flex-start; gap: 9px; width: 100%; height: 28px; padding: 0 8px 0 22px; border-radius: calc(var(--raio-campo) - 4px); background: none; box-shadow: none; color: var(--texto-2) }
.lateral-acervo .lugar:hover { background: var(--campo) }
.lateral-acervo .lugar.aqui { background: var(--botao); color: var(--texto) }
.lateral-acervo .lugar > span:not(.icone-de-app) { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; text-align: left }
.lateral-acervo .lugar svg { flex: none }
.lateral-acervo .lugar > svg:last-child:not(:first-child) { opacity: 0.55 }
.lateral-acervo .com-uso { height: 36px }
.lateral-acervo .seta { position: absolute; z-index: 1; top: 0; width: 22px; height: 100%; padding: 0; background: none; box-shadow: none; opacity: 0.7 }
.lateral-acervo .seta:hover { opacity: 1 }
.uso { display: block; height: 4px; margin-top: 5px; overflow: hidden; border-radius: var(--raio-chave); background: var(--apagado) }
.uso b { display: block; height: 100%; border-radius: inherit; background: var(--ligado) }
.uso.quase-cheio b { background: var(--alerta) }
.acervo .solta { background: var(--botao-foco) !important; box-shadow: inset 0 0 0 1.5px var(--ligado) !important }
</style>
