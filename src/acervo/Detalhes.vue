<script setup lang="ts">
// O painel da direita: a prévia e o que o Windows sabe sobre o que está marcado. Sem nada marcado, fala da pasta.
import { computed, ref, watch } from "vue";
import Icone from "../Icone.vue";
import { mudar } from "../config";
import { acervoDetalhes, acervoTipos } from "../ponte";
import { atual, caminhoDe, passo, semLugar, semPasta } from "./abas";
import Miniatura from "./Miniatura.vue";
import { finalDe, icone, inteiro, partir, quando, tamanho } from "./pasta";
import { medirUma, somaDe, temDentro } from "./somas";
const emit = defineEmits<{ espiar: [] }>();
/** Vazio quando são vários. */
const alvo = computed(() => {
  const a = atual.value, p = a.pasta, onde = passo(a).caminho;
  if (!p || semPasta(onde) || a.marcados.size > 1) return null;
  const i = a.marcados.size ? [...a.marcados][0] : -1;
  if (i < 0 && semLugar(onde)) return null;
  if (i < 0) return { caminho: onde, nome: onde.slice(onde.lastIndexOf("\\") + 1) || onde, pasta: true, icone: p.leitura || p.achados ? "tipo:pasta" : `exe:${onde}`, data: -1, tam: 0, nuvem: false, dela: true, veio: "" };
  const [dentro, nome] = partir(p.nome(i));
  return { caminho: caminhoDe(a, i), nome, pasta: p.ePasta(i), icone: p.lixeira ? (p.ePasta(i) ? "tipo:pasta" : `tipo:${finalDe(nome)}`) : icone(p, i, nome, dentro ? `${onde}\\${dentro}` : onde), data: p.data[i], tam: p.tam[i], nuvem: p.naNuvem(i), dela: false, veio: p.lixeira ? dentro : "" };
});
const varios = computed(() => { const a = atual.value, p = a.pasta; if (!p || a.marcados.size < 2) return null; let tam = 0, pastas = 0; for (const i of a.marcados) if (p.ePasta(i)) pastas++; else tam += p.tam[i]; return { n: a.marcados.size, tam, pastas }; });
const linhas = ref<[string, string][]>([]), tipo = ref("");
let vez = 0;
watch(() => alvo.value?.caminho, async () => {
  const c = alvo.value, minha = ++vez;
  linhas.value = []; tipo.value = "";
  medirUma(c?.pasta ? c.caminho : "");
  if (!c || c.pasta) return;
  // Andando com a seta, só pergunta de quem ficou.
  await new Promise((r) => setTimeout(r, 120));
  if (minha !== vez) return;
  const f = finalDe(c.nome), [t, d]: [Record<string, string>, [string, string][]] = await Promise.all([acervoTipos([f]), c.nuvem || atual.value.pasta?.leitura ? [] : acervoDetalhes(c.caminho).catch(() => [])]);
  if (minha === vez) { tipo.value = t[f] ?? ""; linhas.value = d; }
}, { immediate: true });
const soma = computed(() => (alvo.value?.pasta ? somaDe(alvo.value.caminho) : undefined));
</script>

<template>
  <aside class="detalhes-acervo" aria-label="Detalhes">
    <header><b>Detalhes</b><button aria-label="Fechar os detalhes" title="Fechar (Alt + P)" @click="mudar({ acervo: { painel: false } })"><Icone nome="fechar" :tamanho="11" /></button></header>
    <template v-if="alvo">
      <button class="previa" :disabled="alvo.dela" title="Espiar (Espaço)" @click="emit('espiar')"><Miniatura :key="alvo.caminho" :caminho="alvo.nuvem || atual.pasta?.leitura ? '' : alvo.caminho" :marca="alvo.data" :icone="alvo.icone" :lado="200" /></button>
      <h3>{{ alvo.nome }}</h3>
      <dl>
        <dt>Tipo</dt><dd>{{ alvo.pasta ? "Pasta" : tipo }}</dd>
        <dt>Tamanho</dt><dd v-if="!alvo.pasta">{{ tamanho(alvo.tam) }}</dd><dd v-else>{{ soma === undefined ? "Somando…" : soma === null ? "Não deu para ler" : tamanho(soma.tam) }}</dd>
        <template v-if="soma"><dt>Tem dentro</dt><dd>{{ temDentro(soma) }}</dd></template>
        <template v-if="quando(alvo.data)"><dt>{{ alvo.veio ? "Apagado" : "Modificado" }}</dt><dd>{{ quando(alvo.data) }}</dd></template>
        <template v-if="alvo.veio"><dt>Veio de</dt><dd>{{ alvo.veio }}</dd></template>
        <template v-for="[n, v] in linhas" :key="n"><dt>{{ n }}</dt><dd>{{ v }}</dd></template>
      </dl>
    </template>
    <template v-else-if="varios"><h3>{{ inteiro(varios.n) }} itens</h3><dl><dt>Tamanho</dt><dd>{{ tamanho(varios.tam) }}{{ varios.pastas ? ", sem as pastas" : "" }}</dd></dl></template>
    <p v-else>Marque um arquivo para ver os detalhes.</p>
  </aside>
</template>

<style>
.detalhes-acervo { display: flex; flex-direction: column; gap: 10px; min-height: 0; padding: 6px 14px 14px; overflow: hidden auto; border-left: 1px solid var(--separador); scrollbar-width: none }
.detalhes-acervo header { display: flex; align-items: center; justify-content: space-between; flex: none; height: 26px }
.detalhes-acervo header button { width: 26px; height: 26px; margin-right: -6px; background: none; box-shadow: none }
.detalhes-acervo header button:hover { background: var(--botao-foco) }
.detalhes-acervo .previa { display: grid; flex: none; place-items: center; width: 100%; height: 200px; padding: 0; overflow: hidden; border-radius: var(--raio-campo); background: var(--campo); box-shadow: none; opacity: 1 }
.detalhes-acervo h3 { font: var(--peso-titulo) var(--letra)/20px var(--fonte-titulo); overflow-wrap: anywhere }
.detalhes-acervo dl { display: grid; grid-template-columns: 84px minmax(0, 1fr); gap: 6px 10px; margin: 0; font-size: var(--letra-2) }
.detalhes-acervo dt, .detalhes-acervo p { color: var(--texto-2) }
.detalhes-acervo dd { margin: 0; overflow-wrap: anywhere }
</style>
