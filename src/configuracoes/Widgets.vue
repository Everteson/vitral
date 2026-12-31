<script setup lang="ts">
import { onMounted, ref } from "vue";
import { config, mudar, type App, type Widget } from "../config";
import Icone from "../Icone.vue";
import { widgetsTelas } from "../ponte";
import { nomeDoTam, prender, tipos, vaga, type Tam, type Tipo } from "../widgets/tipos";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";

const telas = ref<{ largura: number; altura: number }[]>([]), escolhendo = ref("");
onMounted(async () => { telas.value = await widgetsTelas(); });
const guardar = (lista: Widget[]) => mudar({ widgets: { lista } });
const trocar = (id: string, m: Partial<Widget>) => guardar(config.value.widgets.lista.map((w) => (w.id === id ? { ...w, ...m } : w)));
async function por(tipo: Tipo, tam: Tam) {
  const l = config.value.widgets.lista, e = telas.value[0] ?? { largura: 1280, altura: 720 };
  await guardar([...l, { id: `${tipo}-${Date.now().toString(36)}`, tipo, tela: 0, tam, estilo: "", apps: null, ...vaga(tam, l.filter((w) => w.tela === 0), e) }]);
}
/** Na outra tela, ele procura um lugar livre. */
const mandar = (w: Widget, tela: number) => trocar(w.id, { tela, ...vaga(w.tam, config.value.widgets.lista.filter((o) => o.tela === tela && o.id !== w.id), telas.value[tela]) });
const crescer = (w: Widget, tam: Tam) => trocar(w.id, { tam, ...prender(w, tam, telas.value[w.tela] ?? { largura: 1e4, altura: 1e4 }) });
const nome = (w: Widget) => tipos.find((t) => t.id === w.tipo);
</script>

<template>
  <h2>Widgets</h2>
  <Linha chave nome="Widgets na área de trabalho" sobre="Ficam atrás das janelas e param de trabalhar quando uma os cobre." :ligada="config.widgets.ligado" @trocar="(ligado) => mudar({ widgets: { ligado } })" />
  <template v-if="config.widgets.ligado">
    <Linha chave nome="Travar no lugar" sobre="Sem isso, é só arrastar. O botão direito em cima de um muda o tamanho dele." :ligada="config.widgets.travados" @trocar="(travados) => mudar({ widgets: { travados } })" />
    <h3>Pôr na tela</h3>
    <div class="galeria-widgets"><button v-for="t in tipos" :key="t.id" @click="por(t.id, t.tam)"><Icone :nome="t.icone" :tamanho="20" /><span><b>{{ t.nome }}</b><small>{{ t.sobre }}</small></span><Icone nome="mais" :tamanho="14" /></button></div>
    <template v-if="config.widgets.lista.length">
      <h3>Na tela <small>{{ config.widgets.lista.length }}</small></h3>
      <div v-for="w in config.widgets.lista" :key="w.id" class="linha-opcao posto">
        <Icone :nome="nome(w)?.icone ?? 'painel'" :tamanho="18" /><b>{{ nome(w)?.nome ?? w.tipo }}</b>
        <button v-if="w.tipo === 'atalhos'" class="com-texto" @click="escolhendo = escolhendo === w.id ? '' : w.id">Apps</button>
        <button v-if="w.tipo === 'relogio'" class="com-texto" @click="trocar(w.id, { estilo: w.estilo ? '' : 'ponteiros' })">{{ w.estilo ? "Ponteiros" : "Números" }}</button>
        <div role="radiogroup" aria-label="Tamanho"><button v-for="(n, t) in nomeDoTam" :key="t" role="radio" :aria-checked="w.tam === t" :title="n" @click="crescer(w, t as Tam)">{{ n.charAt(0) }}</button></div>
        <div v-if="telas.length > 1 || w.tela" role="radiogroup" aria-label="Tela"><button v-for="(_, i) in telas" :key="i" role="radio" :aria-checked="w.tela === i" :title="`Tela ${i + 1}`" @click="mandar(w, i)">{{ i + 1 }}</button></div>
        <button :aria-label="`Tirar ${nome(w)?.nome}`" @click="guardar(config.widgets.lista.filter((x) => x.id !== w.id))"><Icone nome="fechar" :tamanho="12" /></button>
        <div v-if="escolhendo === w.id" class="apps-do-widget"><ListaApps :apps="w.apps ?? config.dash.apps ?? []" :maximo="16" @mudar="(apps: App[]) => trocar(w.id, { apps })" /></div>
      </div>
    </template>
  </template>
</template>

<style>
.galeria-widgets { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 6px }
.galeria-widgets button { display: flex; align-items: center; gap: 12px; width: auto; height: auto; min-height: 52px; padding: 8px 12px; text-align: left; border-radius: var(--raio-campo); background: var(--campo); box-shadow: none }
.galeria-widgets button:hover { background: var(--botao-foco) }
.galeria-widgets span { flex: 1; min-width: 0 }
.galeria-widgets :is(b, small) { display: block; font-weight: 500 }
.galeria-widgets small { font-weight: 400; font-size: var(--letra-2); color: var(--texto-2) }
.linha-opcao.posto { flex-wrap: wrap; justify-content: flex-start; gap: 10px }
.posto > b { flex: 1 }
.posto [role="radiogroup"] { display: flex; gap: 2px; padding: 2px; border-radius: var(--raio-campo); background: var(--campo) }
.posto [role="radio"] { width: 28px; height: 26px; border-radius: calc(var(--raio-campo) - 2px); background: none; box-shadow: none; font-size: var(--letra-2) }
.posto [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.apps-do-widget { flex-basis: 100% }
</style>
