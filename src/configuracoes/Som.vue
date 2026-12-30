<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { config, mudar, type App } from "../config";
import Icone from "../Icone.vue";
import { prontos } from "../mixer/modos";
import { mixerLer, mixerOcupadas, painelAlternar } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import ListaApps from "./ListaApps.vue";
import { sem } from "./listas";

const quanto = [{ id: "0.1", nome: "10%" }, { id: "0.3", nome: "30%" }, { id: "0.5", nome: "50%" }, { id: "0.7", nome: "70%" }], oque = [{ id: "musica", nome: "Só música" }, { id: "navegador", nome: "E navegador" }, { id: "tudo", nome: "Tudo" }] as const;
const som = computed(() => config.value.som), modos = computed(() => [...prontos, ...som.value.modos.map(({ id, nome }) => ({ id, nome }))]);
const ocupadas = ref(false), tocando = ref<App[]>([]);
const olhar = () => window.setTimeout(async () => { ocupadas.value = await mixerOcupadas().catch(() => false); }, 400);
onMounted(async () => { olhar(); const e = await mixerLer().catch(() => null); tocando.value = [...new Map((e?.saidas ?? []).flatMap((s) => s.apps).filter((a) => a.app).map((a) => [a.chave, { id: a.chave, nome: a.nome }])).values()]; });
watch(() => som.value.atalhos, olhar);
const mostrar = (id: string, sim: boolean) => mudar({ som: { escondidos: sim ? som.value.escondidos.filter((e) => e !== id) : [...som.value.escondidos, id] } });
/** A regra que usava o modo apagado sai junto. */
const apagar = (id: string) => mudar({ som: { modos: som.value.modos.filter((m) => m.id !== id), escondidos: som.value.escondidos.filter((e) => e !== id), regras: { ...som.value.regras, lista: som.value.regras.lista.filter((r) => r.modo !== id) } } });
const regras = (parte: Partial<typeof som.value.regras>) => mudar({ som: { regras: { ...som.value.regras, ...parte } } });
const deApps = (apps: App[]) => regras({ lista: apps.map((a) => som.value.regras.lista.find((r) => r.app === a.id) ?? { app: a.id, nome: a.nome, modo: "jogo" }) });
const trocarModo = (app: string, e: Event) => regras({ lista: som.value.regras.lista.map((r) => (r.app === app ? { ...r, modo: (e.target as HTMLSelectElement).value } : r)) });
const podeProteger = computed(() => tocando.value.filter((t) => !som.value.protegidos.some((p) => p.id === t.id)));
</script>

<template>
  <h2>Som</h2>
  <Linha nome="Volume de cada app" sobre="O Mixi, dentro do Vitral e com o tema dele."><button class="com-texto" @click="painelAlternar('mixer', true)">Abrir</button></Linha>
  <Linha chave nome="Abrir pelo ícone do som" sobre="O da bandeja, ao lado da hora. Desligado, ele abre o painel rápido." :ligada="som.icone" @trocar="(icone) => mudar({ som: { icone } })" />
  <Linha chave nome="Atalhos do teclado" :sobre="ocupadas ? 'Alguma combinação já é de outro programa. O Mixi está aberto?' : 'Ctrl + Alt com M (microfone), PgUp e PgDn (app na tela), O (próxima saída) e V (este painel).'" :ligada="som.atalhos" @trocar="(atalhos) => mudar({ som: { atalhos } })" />

  <h3>Modos</h3>
  <ul class="grupo">
    <li v-for="m in modos" :key="m.id"><span>{{ m.nome }}</span><button v-if="m.id.startsWith('meu-')" :aria-label="`Apagar ${m.nome}`" title="Apagar" @click="apagar(m.id)"><Icone nome="lixeira" :tamanho="14" /></button><input type="checkbox" role="switch" :aria-label="`Mostrar ${m.nome}`" :checked="!som.escondidos.includes(m.id)" @change="mostrar(m.id, ($event.target as HTMLInputElement).checked)" /></li>
  </ul>
  <p class="fontes">Para criar um, acerte os volumes no painel e clique no +. O mesmo nome de novo regrava.</p>

  <h3>Sozinho</h3>
  <Linha chave nome="Abaixar a música quando alguém fala" sobre="No Discord, Teams, Zoom, WhatsApp e afins. Volta suave quando a conversa para." :ligada="som.abaixar.ligado" @trocar="(ligado) => mudar({ som: { abaixar: { ...som.abaixar, ligado } } })" />
  <template v-if="som.abaixar.ligado">
    <Escolha nome="Para quanto desce" :valor="String(Math.round(som.abaixar.nivel * 100) / 100)" :opcoes="quanto" @trocar="(v) => mudar({ som: { abaixar: { ...som.abaixar, nivel: +v } } })" />
    <Escolha nome="O que abaixa" :valor="som.abaixar.oque" :opcoes="[...oque]" @trocar="(oque) => mudar({ som: { abaixar: { ...som.abaixar, oque } } })" />
  </template>
  <Linha chave nome="Trocar de modo quando um app abre" :ligada="som.regras.ligado" @trocar="(ligado) => regras({ ligado })" />
  <template v-if="som.regras.ligado">
    <Linha chave nome="Voltar os volumes quando ele fecha" :ligada="som.regras.voltar" @trocar="(voltar) => regras({ voltar })" />
    <ul v-if="som.regras.lista.length" class="grupo"><li v-for="r in som.regras.lista" :key="r.app"><span>{{ r.nome }}</span><select :value="r.modo" :aria-label="`Modo de ${r.nome}`" @change="trocarModo(r.app, $event)"><option v-for="m in modos" :key="m.id" :value="m.id">{{ m.nome }}</option></select></li></ul>
    <ListaApps :apps="som.regras.lista.map((r) => ({ id: r.app, nome: r.nome }))" :maximo="12" @mudar="deApps" />
  </template>

  <h3>Não mexer nestes</h3>
  <ul class="grupo">
    <li v-for="(p, i) in som.protegidos" :key="p.id"><span>{{ p.nome }}</span><button :aria-label="`Tirar ${p.nome}`" @click="mudar({ som: { protegidos: sem(som.protegidos, i) } })"><Icone nome="fechar" :tamanho="12" /></button></li>
    <li v-for="t in podeProteger" :key="t.id"><button class="achado" @click="mudar({ som: { protegidos: [...som.protegidos, t] } })"><Icone nome="mais" :tamanho="14" />{{ t.nome }}</button></li>
  </ul>
  <p class="fontes">Quem escuta o som do PC, como LEDs e papel de parede, para de reagir se o volume dele baixar. Os modos e o automático pulam estes; à mão continua dando.</p>
</template>

<style>
.config .grupo li input[role="switch"] { flex: none; width: 38px; height: 22px; margin-right: 6px; padding: 0; border-radius: var(--raio-chave); background: var(--apagado) }
.config .grupo li input[role="switch"]:checked { background: var(--ligado) }
.grupo select { height: 28px; padding: 0 8px; border: 0; border-radius: calc(var(--raio-campo) - 2px); font: inherit; color: var(--texto); background: var(--botao) }
.grupo select option { color: #111; background: #fff }
</style>
