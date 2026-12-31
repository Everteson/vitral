<script setup lang="ts">
// Os ajustes que todo papel de parede aceita, e o que o autor deixou mudar no escolhido.
import { computed, ref, watch } from "vue";
import { config, type Ajuste } from "../config";
import Icone from "../Icone.vue";
import { muralAjuste, muralEscolher, muralOpcao, muralOpcoes, type OpcaoDoMural } from "../ponte";
import { aparece, deHexa, emHexa } from "./condicao";
import Linha from "./Linha.vue";

const props = defineProps<{ arquivo: string }>();
const lista = ref<OpcaoDoMural[]>([]), aberta = ref(false), erro = ref("");
async function ler() { const a = props.arquivo, v = a ? await muralOpcoes(a).catch(() => []) : []; if (a === props.arquivo) lista.value = v; }
watch(() => props.arquivo, () => { aberta.value = false; lista.value = []; void ler(); }, { immediate: true });

const valores = computed(() => new Map(lista.value.map((o) => [o.nome, o.valor])));
const visiveis = computed(() => {
  const v = lista.value.filter((o) => aparece(o.condicao, (n) => valores.value.get(n)));
  return v.filter((o, i) => o.tipo !== "group" || (v[i + 1] && v[i + 1].tipo !== "group"));
});
const mudadas = computed(() => lista.value.filter((o) => o.valor !== o.padrao).length);
async function por(o: OpcaoDoMural, valor: unknown) {
  erro.value = "";
  o.valor = valor;
  await muralOpcao(props.arquivo, o.nome, valor).catch((e) => { erro.value = String(e); });
}
async function voltar() { await muralOpcao(props.arquivo, "", null).catch((e) => { erro.value = String(e); }); await ler(); }
async function arquivo(o: OpcaoDoMural) { const v = await muralEscolher(false, true).catch((e) => { erro.value = String(e); return null; }); if (v) await por(o, v); }
const de = (e: Event) => (e.target as HTMLInputElement).value;
const casas = (o: OpcaoDoMural) => +(+(o.valor as number)).toFixed(3);

// ---------- ajustes ----------
const NORMAL: Ajuste = { brilho: 100, contraste: 100, saturacao: 100, matiz: 0, encaixe: "", inverter: false, zoom: 100, x: 0, y: 0, velocidade: 100, volume: 100 };
const ajustando = ref(false), a = ref<Ajuste>({ ...NORMAL });
const guardado = computed(() => config.value.mural.ajustes?.[props.arquivo]);
watch([() => props.arquivo, () => JSON.stringify(guardado.value ?? null)], () => { a.value = { ...NORMAL, ...guardado.value }; }, { immediate: true });
watch(() => props.arquivo, () => { ajustando.value = false; });
const pagina = computed(() => /\.html?$/i.test(props.arquivo)), video = computed(() => !pagina.value && !/\.(pkg|json)$/i.test(props.arquivo));
// Cena e página já saem do tamanho da tela: nelas só o livre muda o encaixe.
const encaixes = computed(() => [{ id: "cobrir", nome: "Cobrir" }, ...(video.value ? [{ id: "ajustar", nome: "Ajustar" }, { id: "esticar", nome: "Esticar" }, { id: "centralizar", nome: "Centralizar" }] : []), { id: "livre", nome: "Livre" }]);
const encaixe = computed(() => (encaixes.value.some((e) => e.id === a.value.encaixe) ? a.value.encaixe : video.value && !config.value.mural.encher ? "ajustar" : "cobrir"));
type Numero = "brilho" | "contraste" | "saturacao" | "matiz" | "zoom" | "x" | "y" | "velocidade" | "volume";
const barras = computed(() => {
  const b = (id: Numero, nome: string, min: number, max: number, marca = "%") => ({ id, nome, min, max, marca });
  return [
    ...(encaixe.value === "livre" ? [b("zoom", "Zoom", 10, 400), b("x", "Posição horizontal", -100, 100, ""), b("y", "Posição vertical", -100, 100, "")] : []),
    b("brilho", "Brilho", 0, 200), b("contraste", "Contraste", 0, 200), b("saturacao", "Saturação", 0, 200), b("matiz", "Matiz", -180, 180, "°"),
    ...(pagina.value ? [] : [b("velocidade", "Velocidade", 10, 200)]),
    b("volume", "Volume", 0, 100),
  ];
});
async function ajustar(parte: Partial<Ajuste>) { erro.value = ""; a.value = { ...a.value, ...parte }; await muralAjuste(props.arquivo, a.value).catch((e) => { erro.value = String(e); }); }
async function normal() { erro.value = ""; a.value = { ...NORMAL }; await muralAjuste(props.arquivo, null).catch((e) => { erro.value = String(e); }); }
</script>

<template>
  <div v-if="props.arquivo" class="opcoes-mural ajustes-mural">
    <button class="abre-opcoes" :aria-expanded="ajustando" @click="ajustando = !ajustando"><Icone nome="engrenagem" :tamanho="14" /><span>Cor, encaixe e som</span><small>{{ guardado ? "mudado" : "" }}</small><Icone :nome="ajustando ? 'cima' : 'baixo'" :tamanho="14" /></button>
    <template v-if="ajustando">
      <p v-if="erro" class="nota-mural">{{ erro }}</p>
      <div class="lista-opcoes">
        <Linha nome="Encaixe"><select aria-label="Encaixe" :value="encaixe" @change="ajustar({ encaixe: de($event) as Ajuste['encaixe'] })"><option v-for="e in encaixes" :key="e.id" :value="e.id">{{ e.nome }}</option></select></Linha>
        <Linha chave nome="Inverter na horizontal" :ligada="a.inverter" @trocar="(inverter) => ajustar({ inverter })" />
        <Linha v-for="b in barras" :key="b.id" :nome="b.nome" :sobre="b.id === 'volume' && !config.mural.som ? 'O som está desligado em Como toca' : undefined">
          <span class="desliza"><input type="range" :min="b.min" :max="b.max" step="1" :value="a[b.id]" :aria-label="b.nome" @input="a[b.id] = +de($event)" @change="ajustar({ [b.id]: +de($event) })" /><output>{{ a[b.id] }}{{ b.marca }}</output></span>
        </Linha>
      </div>
      <button v-if="guardado" class="com-texto volta-opcoes" @click="normal"><Icone nome="desfazer" :tamanho="14" />Voltar ao padrão</button>
    </template>
  </div>
  <div v-if="lista.length" class="opcoes-mural">
    <button class="abre-opcoes" :aria-expanded="aberta" @click="aberta = !aberta"><Icone nome="engrenagem" :tamanho="14" /><span>Opções deste papel de parede</span><small>{{ mudadas ? `${mudadas} ${mudadas > 1 ? "mudadas" : "mudada"}` : "" }}</small><Icone :nome="aberta ? 'cima' : 'baixo'" :tamanho="14" /></button>
    <template v-if="aberta">
      <p v-if="erro" class="nota-mural">{{ erro }}</p>
      <div class="lista-opcoes">
        <template v-for="o in visiveis" :key="o.nome">
          <h4 v-if="o.tipo === 'group'">{{ o.texto }}</h4>
          <Linha v-else-if="o.tipo === 'bool'" chave :nome="o.texto" :ligada="!!o.valor" @trocar="(v) => por(o, v)" />
          <Linha v-else :nome="o.texto">
            <span v-if="o.tipo === 'slider'" class="desliza"><input type="range" :min="o.min" :max="o.max" :step="o.passo" :value="o.valor" :aria-label="o.texto" @input="o.valor = +de($event)" @change="por(o, +de($event))" /><output>{{ casas(o) }}</output></span>
            <select v-else-if="o.tipo === 'combo'" :aria-label="o.texto" :value="o.escolhas.findIndex((e) => String(e.valor) === String(o.valor))" @change="por(o, o.escolhas[+de($event)].valor)"><option v-for="(e, n) in o.escolhas" :key="n" :value="n">{{ e.nome }}</option></select>
            <input v-else-if="o.tipo === 'color'" type="color" :value="emHexa(o.valor)" :aria-label="o.texto" @change="por(o, deHexa(de($event)))" />
            <input v-else-if="o.tipo === 'textinput'" class="texto-opcao" type="text" spellcheck="false" :value="o.valor" :aria-label="o.texto" @change="por(o, de($event))" />
            <span v-else-if="o.tipo === 'atalho'" class="dois atalho-opcao"><input class="texto-opcao" type="text" spellcheck="false" placeholder="Programa, pasta ou site" :value="o.valor" :aria-label="o.texto" @change="por(o, de($event).trim().replace(/^www\./i, 'https://www.'))" /><button class="com-texto" @click="arquivo(o)">Escolher</button></span>
            <span v-else class="dois"><button v-if="o.valor" class="com-texto" @click="por(o, o.padrao)">Tirar</button><button class="com-texto" @click="arquivo(o)">{{ o.valor ? "Trocar" : "Escolher" }}</button></span>
          </Linha>
        </template>
      </div>
      <button v-if="mudadas" class="com-texto volta-opcoes" @click="voltar"><Icone nome="desfazer" :tamanho="14" />Voltar tudo ao original</button>
    </template>
  </div>
</template>

<style>
.opcoes-mural { margin-top: 6px; border-radius: var(--raio-campo); background: var(--campo) }
.abre-opcoes { display: flex; align-items: center; gap: 10px; width: 100%; height: 38px; padding: 0 12px; border-radius: var(--raio-campo); background: none; box-shadow: none }
.abre-opcoes span { flex: 1; text-align: left }
.abre-opcoes small { font-size: var(--letra-2); color: var(--texto-2) }
.lista-opcoes { max-height: 340px; padding: 0 6px 6px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.lista-opcoes .linha-opcao { min-height: 40px; padding: 4px 8px; background: none }
.lista-opcoes .linha-opcao + .linha-opcao { margin-top: 0 }
.lista-opcoes .linha-opcao > span:first-child { min-width: 0; overflow-wrap: anywhere }
.lista-opcoes h4 { margin: 10px 8px 4px; font: var(--peso-titulo) var(--letra-2) var(--fonte); color: var(--texto-2) }
.desliza { display: flex; flex: none; align-items: center; gap: 8px; width: 210px }
.desliza input { flex: 1; min-width: 0; accent-color: var(--ligado) }
.desliza output { width: 44px; font-size: var(--letra-2); text-align: right; font-variant-numeric: tabular-nums; color: var(--texto-2) }
.lista-opcoes :is(select, .texto-opcao) { flex: none; width: 210px; height: 30px; padding: 0 8px; border: 0; outline: 0; border-radius: var(--raio-campo); font: inherit; color: var(--texto); background: var(--botao) }
.lista-opcoes option { color: var(--texto); background: var(--menu-fundo) }
.lista-opcoes :is(select, .texto-opcao):focus-visible { box-shadow: 0 0 0 1.5px var(--ligado) }
.lista-opcoes input[type="color"] { flex: none; width: 44px; height: 26px; padding: 0; border: 0; border-radius: var(--raio-campo); background: none; cursor: pointer }
.dois { display: flex; flex: none; gap: 6px }
.lista-opcoes .atalho-opcao .texto-opcao { width: 170px }
.opcoes-mural .volta-opcoes { display: inline-flex; align-items: center; gap: 8px; width: auto; height: 32px; margin: 2px 8px 8px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px) }
</style>
