<script setup lang="ts">
// Os botões do dia a dia, embaixo do caminho.
import { computed } from "vue";
import { config, mudar } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import { atual, dividido, dividir, mudarJeito, ordenarPor, passo, semLugar } from "./abas";
import { eCaixa } from "./pasta";
import { apagar, colar, comecarNome, copiar, desfazer, esvaziar, extrair, novo, ondeMexer, restaurar } from "./tarefas";
const emit = defineEmits<{ abrir: [e: MouseEvent, linhas: { nome: string; icone: NomeIcone; fazer: () => unknown; separa?: boolean }[]]; windows: [] }>();
const pasta = computed(() => !!atual.value.pasta && !!ondeMexer()), tem = computed(() => !!atual.value.pasta && !atual.value.pasta.leitura && !atual.value.pasta.lixeira && !semLugar(passo(atual.value).caminho) && atual.value.marcados.size > 0);
const botoes = computed(() => [
  { nome: "Recortar", tecla: "Ctrl + X", icone: "recortar", vale: tem.value, fazer: () => copiar(true) }, { nome: "Copiar", tecla: "Ctrl + C", icone: "copiar", vale: tem.value || !!atual.value.pasta?.leitura && atual.value.marcados.size > 0, fazer: () => copiar(false) }, { nome: "Colar", tecla: "Ctrl + V", icone: "colar", vale: pasta.value, fazer: () => colar() },
  { nome: "Renomear", tecla: "F2", icone: "renomear", vale: tem.value, fazer: comecarNome }, { nome: "Mandar para a Lixeira", tecla: "Delete", icone: "lixeira", vale: tem.value || !!atual.value.pasta?.lixeira && atual.value.marcados.size > 0, fazer: () => apagar(false) },
] as const);
/** Dentro de um compactado, ou com um deles marcado. */
const caixa = computed(() => { const a = atual.value, p = a.pasta; return !!p && !p.lixeira && (p.leitura || (a.marcados.size > 0 && a.marcados.size < 20 && [...a.marcados].every((i) => i < p.n && !p.ePasta(i) && eCaixa(p.nome(i))))); });
const criar = (e: MouseEvent) => emit("abrir", e, [{ nome: "Pasta", icone: "pasta", fazer: () => novo("pasta") }, { nome: "Documento de texto", icone: "legenda", fazer: () => novo("texto") }]);
const ordem = (e: MouseEvent) => emit("abrir", e, [...([["nome", "Nome"], ["data", "Modificado"], ["tipo", "Tipo"], ["tamanho", "Tamanho"]] as const).map(([o, nome]) => ({ nome, icone: (atual.value.ordem === o ? (atual.value.desce ? "baixo" : "cima") : "lista") as NomeIcone, fazer: () => ordenarPor(atual.value, o) })), { nome: config.value.acervo.ocultos ? "Esconder os ocultos" : "Mostrar os ocultos", icone: "busca" as NomeIcone, separa: true, fazer: () => mudar({ acervo: { ocultos: !config.value.acervo.ocultos } }) }, { nome: config.value.acervo.tamanhos ? "Não somar as pastas" : "Somar o tamanho das pastas", icone: "grafico" as NomeIcone, fazer: () => mudar({ acervo: { tamanhos: !config.value.acervo.tamanhos } }) }]);
</script>

<template>
  <div class="ferramentas-acervo" role="toolbar" aria-label="Ferramentas">
    <button class="com-nome" :disabled="!pasta" title="Nova pasta (Ctrl + Shift + N)" @click="criar"><Icone nome="mais" :tamanho="14" />Novo<Icone nome="baixo" :tamanho="11" /></button><i />
    <button v-for="b in botoes" :key="b.nome" :disabled="!b.vale" :aria-label="b.nome" :title="`${b.nome} (${b.tecla})`" @click="b.fazer()"><Icone :nome="b.icone" /></button><i />
    <button aria-label="Desfazer" title="Desfazer (Ctrl + Z)" @click="desfazer(false)"><Icone nome="desfazer" /></button><button aria-label="Refazer" title="Refazer (Ctrl + Y)" @click="desfazer(true)"><Icone nome="refazer" /></button>
    <template v-if="atual.pasta?.lixeira"><i /><button class="com-nome" :disabled="!atual.marcados.size" title="Cada um volta para onde estava" @click="restaurar"><Icone nome="desfazer" />Restaurar</button><button class="com-nome" :disabled="!atual.pasta.n" @click="esvaziar"><Icone nome="lixeira" />Esvaziar</button></template>
    <template v-if="caixa"><i /><button class="com-nome" :title="atual.pasta?.leitura && atual.marcados.size ? 'Extrair os marcados para o lado do compactado' : 'Extrair tudo para o lado do compactado'" @click="extrair"><Icone nome="caixa" />{{ atual.pasta?.leitura && !atual.marcados.size ? "Extrair tudo" : "Extrair" }}</button></template>
    <span />
    <button class="com-nome" :disabled="!atual.pasta" @click="ordem">Ordenar<Icone nome="baixo" :tamanho="11" /></button>
    <button :aria-label="atual.vista === 'lista' ? 'Ver em grade' : 'Ver em lista'" :title="atual.vista === 'lista' ? 'Ver em grade (Ctrl + 2)' : 'Ver em lista (Ctrl + 1)'" :disabled="!atual.pasta" @click="mudarJeito(atual, { vista: atual.vista === 'lista' ? 'grade' : 'lista' })"><Icone :nome="atual.vista === 'lista' ? 'grade' : 'lista'" /></button>
    <button :aria-pressed="!!dividido" aria-label="Dois painéis" title="Dois painéis, lado a lado (Ctrl + \). F6 troca de lado" @click="dividir"><Icone nome="dividir" /></button>
    <button :aria-pressed="config.acervo.painel" aria-label="Detalhes" title="Painel de detalhes (Alt + P)" @click="mudar({ acervo: { painel: !config.acervo.painel } })"><Icone nome="detalhes" /></button>
    <button :disabled="!pasta" aria-label="Mais opções do Windows" title="Mais opções do Windows" @click="emit('windows')"><Icone nome="reticencias" /></button>
  </div>
</template>

<style>
.ferramentas-acervo { display: flex; align-items: center; gap: 2px; padding: 0 10px 4px; border-bottom: 1px solid var(--separador) }
.ferramentas-acervo button { flex: none; width: 34px; height: 30px; background: none; box-shadow: none }
.ferramentas-acervo button:not(:disabled):hover { background: var(--botao-foco) }
.ferramentas-acervo [aria-pressed="true"] { background: var(--botao) }
.ferramentas-acervo .com-nome { display: flex; align-items: center; gap: 7px; width: auto; padding: 0 10px; border-radius: calc(var(--raio-campo) - 2px) }
.ferramentas-acervo > i { flex: none; width: 1px; height: 18px; margin: 0 6px; background: var(--separador) }
.ferramentas-acervo > span { flex: 1 }
</style>
