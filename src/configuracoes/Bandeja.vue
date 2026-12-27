<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { config, mudar } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import { indicadores } from "../indicadores";
import { bandejaLer, topoLer, type IconeBandeja } from "../ponte";
import Linha from "./Linha.vue";

const icones = ref<IconeBandeja[]>([]);
const ler = async () => { const [l, e] = await Promise.all([bandejaLer().catch(() => []), topoLer(false).catch(() => undefined)]); icones.value = [...l, ...indicadores(e)]; };
const bate = window.setInterval(ler, 2000);
onMounted(ler);
onBeforeUnmount(() => clearInterval(bate));
/** Um programa pode ter mais de um ícone; aqui ele aparece uma vez. Quem está escondido e fechado também entra, para poder voltar. */
const programas = computed(() => {
  const v = new Map<string, { app: string; dica: string; imagem: string | null; icone?: NomeIcone }>();
  for (const i of icones.value) if (!v.has(i.app)) v.set(i.app, { app: i.app, dica: i.dica.split("\n")[0].trim(), imagem: i.imagem, icone: i.icone });
  for (const app of config.value.bandeja.escondidos) if (!v.has(app)) v.set(app, { app, dica: "", imagem: null });
  return [...v.values()].sort((a, b) => a.app.localeCompare(b.app));
});
function trocar(app: string, ver: boolean) { const e = config.value.bandeja.escondidos.filter((x) => x !== app); void mudar({ bandeja: { escondidos: ver ? e : [...e, app] } }); }
</script>

<template>
  <h2>Bandeja</h2>
  <Linha chave nome="Mostrar os ícones dos apps" sobre="Os que ficam ao lado do relógio do Windows, no canto de baixo e no estilo do dock. Arraste um ícone para mudar a ordem." :ligada="config.bandeja.ligada" @trocar="(ligada) => mudar({ bandeja: { ligada } })" />
  <Linha v-if="config.bandeja.ligada" chave nome="Data e hora" sobre="No fim da bandeja. O clique abre a agenda." :ligada="config.bandeja.hora" @trocar="(hora) => mudar({ bandeja: { hora } })" />
  <template v-if="config.bandeja.ligada && programas.length">
    <h3>Quais aparecem</h3>
    <ul class="grupo quais">
      <li v-for="p in programas" :key="p.app"><label><img v-if="p.imagem" :src="p.imagem" alt="" width="16" height="16" /><Icone v-else-if="p.icone" :nome="p.icone" :tamanho="16" /><i v-else /><span>{{ p.dica || p.app }}</span><input type="checkbox" role="switch" :checked="!config.bandeja.escondidos.includes(p.app)" @change="trocar(p.app, ($event.target as HTMLInputElement).checked)" /></label></li>
    </ul>
  </template>
</template>

<style>
.quais label { flex: 1; min-width: 0; gap: 10px; cursor: pointer }
.quais :is(img, svg, i) { flex: none; width: 16px; height: 16px }
.quais label span { flex: 1; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.grupo.quais input { flex: none; width: 38px; height: 22px; padding: 0; background: var(--apagado); border-radius: var(--raio-chave) }
.grupo.quais input:checked { background: var(--ligado) }
</style>
