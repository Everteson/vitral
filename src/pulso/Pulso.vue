<script setup lang="ts">
// O gerenciador de tarefas: o que pesa, o que aconteceu, e quem está usando o quê.
import { marcarLente } from "../cartoes";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
import { mudar } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import { acervoJanela, configAbrir, mostrarJanela, moverVidro, ouvir, pulsoAlvo } from "../ponte";
import { tema } from "../temas";
import { alvo, busca, bytes, comecar, duracao, erro, leitura, num, parar, passo, pausado, pergunta, recado, tela } from "./estado";
import { menu } from "./menu";
import AoLigar from "./AoLigar.vue";
import Conexoes from "./Conexoes.vue";
import Desempenho from "./Desempenho.vue";
import Historico from "./Historico.vue";
import Processos from "./Processos.vue";
import QuemUsa from "./QuemUsa.vue";
import Servicos from "./Servicos.vue";

const telas: { id: string; nome: string; icone: NomeIcone; tela: Component; busca?: string }[] = [
  { id: "processos", nome: "Processos", icone: "painel", tela: Processos, busca: "Nome, número, janela ou serviço" },
  { id: "desempenho", nome: "Desempenho", icone: "pulso", tela: Desempenho },
  { id: "historico", nome: "Histórico", icone: "relogio", tela: Historico },
  { id: "conexoes", nome: "Conexões", icone: "globo", tela: Conexoes, busca: "Porta, endereço ou programa, como 8080" },
  { id: "quem", nome: "Quem está usando", icone: "cadeado", tela: QuemUsa },
  { id: "ligar", nome: "Ao ligar o PC", icone: "sair", tela: AoLigar, busca: "Nome ou comando" },
  { id: "servicos", nome: "Serviços", icone: "engrenagem", tela: Servicos, busca: "Nome ou descrição" },
];
const atual = computed(() => telas.find((t) => t.id === tela.value) ?? telas[0]), pc = computed(() => leitura.value?.pc);
const maximizada = ref(false), campo = ref<HTMLInputElement>(), caixa = ref<HTMLElement>();
const trocar = (id: string) => { if (tela.value !== id) busca.value = ""; tela.value = id; };
const vidro = () => moverVidro([{ x: 0, y: 0, w: innerWidth, h: innerHeight, r: tema.value.raioPainel }], 1, 0, tema.value.comVidro);
watch([tema, maximizada], () => nextTick(vidro)); marcarLente(); ouvir("vidro", () => void vidro());
watch(pergunta, async (p) => { if (p) { await nextTick(); caixa.value?.querySelector<HTMLElement>("[data-foco]")?.focus(); } });
async function olharAlvo() { const a = await pulsoAlvo(); if (a) { alvo.value = a; tela.value = "quem"; } }
function tecla(e: KeyboardEvent) {
  if (e.key === "Escape") { if (pergunta.value) pergunta.value.responder(false); else if (menu.value) menu.value = null; else if (busca.value) busca.value = ""; return; }
  if (pergunta.value) return;
  if (e.ctrlKey && e.key.toLowerCase() === "f") { e.preventDefault(); campo.value?.focus(); campo.value?.select(); }
  else if (e.ctrlKey && /^[1-7]$/.test(e.key)) { e.preventDefault(); trocar(telas[+e.key - 1].id); }
  else if (e.ctrlKey && e.key.toLowerCase() === "w") void acervoJanela("fechar");
  else if (e.key.length === 1 && e.key !== " " && !e.ctrlKey && !e.altKey && atual.value.busca && !(e.target as HTMLElement).closest("input, select, textarea")) campo.value?.focus();
}
addEventListener("keydown", tecla); addEventListener("resize", vidro); addEventListener("blur", () => (menu.value = null));
onMounted(async () => {
  ouvir("maximizada", (m) => (maximizada.value = m)); ouvir("pulso-alvo", olharAlvo);
  ouvir("tauri://drag-drop", ({ paths }) => { if (paths[0]) { alvo.value = paths[0]; tela.value = "quem"; } });
  await olharAlvo();
  // Leitura lenta não segura a janela.
  await Promise.race([comecar(), new Promise((r) => setTimeout(r, 400))]);
  await nextTick(); await vidro(); await mostrarJanela();
});
onBeforeUnmount(parar);
const passos = [1, 2, 5, 10];
</script>

<template>
  <div class="pulso placa" :class="{ maximizada }" @pointerdown.capture="($event.target as HTMLElement).closest('.menu-acervo') || (menu = null)" @contextmenu.prevent>
    <header class="topo-pulso" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ atual.nome }}</h1>
      <label v-if="atual.busca" class="filtro-acervo"><Icone nome="busca" :tamanho="14" /><input ref="campo" v-model="busca" type="text" spellcheck="false" maxlength="120" :aria-label="`Buscar: ${atual.busca}`" :placeholder="atual.busca" /><button v-if="busca" type="button" aria-label="Limpar" @click="busca = ''"><Icone nome="fechar" :tamanho="10" /></button></label>
      <span class="estica" data-tauri-drag-region />
      <div class="botoes-janela">
        <button aria-label="Minimizar" @click="acervoJanela('minimizar')"><Icone nome="minimizar" :tamanho="14" /></button>
        <button :aria-label="maximizada ? 'Restaurar' : 'Maximizar'" @click="acervoJanela('maximizar')"><Icone :nome="maximizada ? 'restaurar' : 'maximizar'" :tamanho="14" /></button>
        <button class="x" aria-label="Fechar" @click="acervoJanela('fechar')"><Icone nome="fechar" :tamanho="14" /></button>
      </div>
    </header>
    <nav aria-label="Telas do Pulso">
      <button v-for="(t, i) in telas" :key="t.id" :aria-current="t.id === tela ? 'page' : undefined" :title="`${t.nome} (Ctrl + ${i + 1})`" @click="trocar(t.id)"><Icone :nome="t.icone" :tamanho="18" /><span>{{ t.nome }}</span></button>
      <span class="estica" /><button title="Configurações do Vitral" @click="configAbrir()"><Icone nome="engrenagem" :tamanho="18" /><span>Configurações</span></button>
    </nav>
    <main><component :is="atual.tela" v-if="leitura" :key="atual.id" /><p v-else class="espera">{{ erro || "Lendo os processos…" }}</p></main>
    <footer>
      <span v-if="recado || erro" class="recado" role="status">{{ recado || erro }}</span>
      <template v-else-if="pc && leitura"><span>{{ num(leitura.processos.length) }} processos</span><span>{{ num(pc.threads) }} threads</span><span>{{ num(pc.alcas) }} alças</span><span>{{ bytes(pc.cache) }} em cache</span><span>Ligado há {{ duracao(pc.ligadoMs / 1000) }}</span></template>
      <span class="estica" />
      <label>Atualiza a cada<select :value="passo" @change="mudar({ pulso: { passo: +($event.target as HTMLSelectElement).value } })"><option v-for="p in passos" :key="p" :value="p">{{ p }} s</option></select></label>
      <button :aria-label="pausado ? 'Continuar' : 'Pausar'" :aria-pressed="pausado" :title="pausado ? 'Continuar' : 'Pausar'" @click="pausado = !pausado"><Icone :nome="pausado ? 'tocar' : 'pausar'" :tamanho="13" /></button>
    </footer>
    <div v-if="menu" class="menu-acervo" role="menu" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"><button v-for="l in menu.linhas" :key="l.nome" role="menuitem" :class="{ separa: l.separa }" @click="menu = null; l.fazer()"><Icone :nome="l.icone" />{{ l.nome }}</button></div>
    <div v-if="pergunta" class="veu-acervo" @pointerdown.self="pergunta.responder(false)">
      <div ref="caixa" class="caixa-acervo" role="alertdialog" aria-modal="true"><h2>{{ pergunta.titulo }}</h2><p>{{ pergunta.texto }}</p><div class="botoes"><button @click="pergunta.responder(false)">Cancelar</button><button class="principal com-cadeado" data-foco @click="pergunta.responder(true)"><Icone v-if="pergunta.cadeado" nome="cadeado" :tamanho="13" />{{ pergunta.botao }}</button></div></div>
    </div>
  </div>
</template>

<style>
.pulso { position: absolute; inset: 0; display: grid; grid-template: 44px minmax(0, 1fr) 32px / 184px minmax(0, 1fr); overflow: hidden; border-radius: min(8px, var(--raio-painel)); --placa: var(--placa-cheia); font-size: var(--letra) }
.pulso.maximizada { border-radius: 0 }
.pulso.maximizada::after { display: none }
.pulso > :is(.topo-pulso, footer) { grid-column: 1 / -1 }
.topo-pulso { display: flex; align-items: center; gap: 16px; padding-left: 20px }
.topo-pulso h1 { width: 164px; font: var(--peso-titulo) var(--letra-titulo)/24px var(--fonte-titulo); white-space: nowrap }
.topo-pulso .filtro-acervo { flex: 0 1 380px }
.pulso .estica { flex: 1 }
.pulso nav { display: flex; flex-direction: column; gap: 2px; padding: 4px 8px 8px }
.pulso nav button { display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; height: 36px; padding: 0 12px; border-radius: calc(var(--raio-campo) - 2px); background: none; box-shadow: none; color: var(--texto-2) }
.pulso nav button:hover { background: var(--campo) }
.pulso nav svg { flex: none }
.pulso nav [aria-current] { background: var(--botao); color: var(--texto) }
.pulso > main { display: flex; flex-direction: column; gap: 8px; min-width: 0; min-height: 0; padding: 4px 12px 8px 0 }
.pulso > main > :last-child { flex: 1; min-height: 0 }
.pulso .espera { display: grid; place-items: center; color: var(--texto-2) }
.pulso > footer { display: flex; align-items: center; gap: 18px; padding: 0 12px 0 20px; font-size: var(--letra-2); color: var(--texto-2); border-top: 1px solid var(--separador); white-space: nowrap; font-variant-numeric: tabular-nums }
.pulso > footer .recado { overflow: hidden; text-overflow: ellipsis; color: var(--texto) }
.pulso > footer label { display: flex; align-items: center; gap: 6px }
.pulso > footer select { height: 22px; font-size: var(--letra-2) }
.pulso > footer button { width: 24px; height: 22px; border-radius: calc(var(--raio-campo) - 6px) }
.pulso :is(button, select):focus-visible { outline: 2px solid var(--ligado); outline-offset: -2px }
.pulso .com-cadeado { display: flex; gap: 8px }
.faixa-pulso { display: flex; flex: none; align-items: center; gap: 10px }
.opcoes-pulso { display: flex; gap: 2px; padding: 2px; border-radius: calc(var(--raio-campo) - 2px); background: var(--campo) }
.opcoes-pulso button { width: auto; min-width: 32px; height: 28px; padding: 0 10px; border-radius: calc(var(--raio-campo) - 4px); background: none; box-shadow: none; color: var(--texto-2); white-space: nowrap }
.opcoes-pulso button:hover { background: var(--botao) }
.opcoes-pulso [aria-checked="true"] { background: var(--botao-foco); color: var(--texto) }
.faixa-pulso .so-icone { width: 32px; height: 32px; border-radius: calc(var(--raio-campo) - 2px) }
.faixa-pulso .com-nome { display: flex; align-items: center; gap: 8px; width: auto; height: 32px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px); white-space: nowrap }
.pulso .fraco { color: var(--texto-2) }
@media (max-width: 859px) { .pulso { grid-template-columns: 52px minmax(0, 1fr) } .pulso nav span:not(.estica) { display: none } .pulso nav button { padding: 0 9px } .topo-pulso h1 { width: auto } .pulso > footer span:nth-of-type(n + 4):not(.estica) { display: none } }
</style>
