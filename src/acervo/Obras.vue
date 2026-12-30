<script setup lang="ts">
// O que está andando e as perguntas: nome repetido, apagar de vez e o que não deu certo.
import { computed, nextTick, reactive, ref, watch } from "vue";
import Icone from "../Icone.vue";
import { acervoInsistir, acervoObra, acervoResponder, type Obra, pulsoAbrir } from "../ponte";
import { dizer } from "./abas";
import { amigavel } from "./lugares";
import { inteiro, quando, tamanho } from "./pasta";
import { pedindo } from "./senha";
import { apagar, confirmar, falhou, obras, pergunta } from "./tarefas";
const nomes: Record<string, string> = { copiar: "Copiando", mover: "Movendo", lixeira: "Mandando para a Lixeira", apagar: "Apagando", atalho: "Criando atalhos", desfazer: "Desfazendo", refazer: "Refazendo", extrair: "Extraindo", compactar: "Compactando", voltar: "Restaurando", esvaziar: "Esvaziando a Lixeira" };
// O que acaba num instante não precisa de cartão.
const andando = computed(() => obras.value.filter((o) => o.ms > 600 && pergunta.value?.id !== o.id));
// ---------- o histórico da velocidade ----------
/** Como no Windows: para a direita é o quanto já foi, para cima é a velocidade naquele ponto. */
const historico = reactive(new Map<number, { p: number; v: number }[]>()), antes = new Map<number, { bytes: number; ms: number }>(), ultimos = new Map<number, { bytes: number; ms: number }[]>();
watch(obras, (lista) => {
  for (const id of [...historico.keys()]) if (!lista.some((o) => o.id === id)) { historico.delete(id); antes.delete(id); ultimos.delete(id); }
  for (const o of lista) {
    const a = antes.get(o.id);
    if (!o.total || (a && o.ms - a.ms < 120)) continue;
    antes.set(o.id, { bytes: o.bytes, ms: o.ms });
    ultimos.set(o.id, [...(ultimos.get(o.id) ?? []).filter((u) => o.ms - u.ms < 2000), { bytes: o.bytes, ms: o.ms }]);
    if (!a || o.parada || o.bytes < a.bytes) continue;
    const h = historico.get(o.id) ?? [], ultima = h[h.length - 1]?.v, v = ((o.bytes - a.bytes) / (o.ms - a.ms)) * 1000;
    // Um pouco de memória, para a linha não virar serra.
    h.push({ p: o.bytes / o.total, v: ultima === undefined ? v : ultima * 0.6 + v * 0.4 });
    // Cópia de horas não pode juntar pontos para sempre: junta de dois em dois.
    historico.set(o.id, h.length > 400 ? h.filter((_, i) => i % 2) : h);
  }
});
/** A média dos últimos 2 segundos: o disco anda aos trancos, e o número de cada instante só confunde. */
function velocidade(o: Obra) { const u = ultimos.get(o.id) ?? [], a = u[0], b = u[u.length - 1]; return u.length > 1 && b.ms - a.ms > 300 ? ((b.bytes - a.bytes) / (b.ms - a.ms)) * 1000 : (o.bytes / Math.max(o.ms, 1)) * 1000; }
const L = 320, A = 64;
function desenho(o: Obra) {
  const h = historico.get(o.id);
  if (!h || h.length < 3) return null;
  const maior = Math.max(...h.map((x) => x.v)) * 1.15 || 1, y = (v: number) => (A - (v / maior) * A).toFixed(1), linha = h.map((x) => `${(x.p * L).toFixed(1)} ${y(x.v)}`).join("L"), v = h[h.length - 1].v;
  return { area: `M0 ${A}L${`0 ${y(h[0].v)}`}L${linha}L${(h[h.length - 1].p * L).toFixed(1)} ${A}Z`, linha: `M0 ${y(h[0].v)}L${linha}`, y: +y(v), v };
}
const parte = (o: Obra) => (o.total ? o.bytes / o.total : o.quantos ? o.feitos / o.quantos : 0);
function resto(o: Obra) {
  if (o.parada) return "Em pausa";
  const p = parte(o), s = p > 0.02 ? (o.ms / 1000) * (1 / p - 1) : 0, agora = o.total ? velocidade(o) : 0, v = !o.total ? "" : agora ? `${tamanho(agora)}/s` : "esperando o disco";
  return [o.quantos > 1 ? `${inteiro(o.feitos)} de ${inteiro(o.quantos)}` : "", v, s > 1 ? (s > 90 ? `faltam ${Math.round(s / 60)} min` : `faltam ${Math.ceil(s)} s`) : ""].filter(Boolean).join(", ");
}
function responder(e: "substituir" | "pular" | "ambos" | null) { const p = pergunta.value; pergunta.value = null; if (p) void acervoResponder(p.id, e); }
const decidir = (sim: boolean) => { const c = confirmar.value; confirmar.value = null; if (c) void (sim ? c.fazer() : c.nao?.()); };
function insistir() { const f = falhou.value; falhou.value = null; if (f) void acervoInsistir(f.id).then(() => dizer("Feito como administrador."), dizer); }
function deVez() { const f = falhou.value; falhou.value = null; if (f) apagar(true, f.falhas.map((x) => x.caminho)); }
const senha = ref("");
watch(pedindo, () => (senha.value = ""));
const caixa = ref<HTMLElement>(), aberta = computed(() => !!(pedindo.value || pergunta.value || confirmar.value || falhou.value));
watch([aberta, pedindo], async ([a]) => { if (a) { await nextTick(); caixa.value?.querySelector<HTMLElement>("[data-foco]")?.focus(); } });
function tecla(e: KeyboardEvent) { if (!aberta.value) return false; if (e.key === "Escape") { if (pedindo.value) pedindo.value.responder(null); else if (pergunta.value) responder(null); else if (confirmar.value) decidir(false); else falhou.value = null; } return true; }
defineExpose({ tecla });
</script>

<template>
  <div v-if="andando.length" class="obras-acervo" role="status">
    <section v-for="o in andando" :key="o.id">
      <b>{{ nomes[o.acao] }}</b><small>{{ o.nome }}</small>
      <button :aria-label="o.parada ? 'Continuar' : 'Pausar'" @click="acervoObra(o.id, o.parada ? 'seguir' : 'parar')"><Icone :nome="o.parada ? 'tocar' : 'pausar'" :tamanho="13" /></button><button aria-label="Cancelar" @click="acervoObra(o.id, 'cancelar')"><Icone nome="fechar" :tamanho="12" /></button>
      <svg v-if="desenho(o)" class="grafico-obra" :viewBox="`0 0 ${L} ${A}`" preserveAspectRatio="none" role="img" aria-label="Velocidade da cópia"><path class="area" :d="desenho(o)!.area" /><path class="linha" :d="desenho(o)!.linha" /><line x1="0" :x2="L" :y1="desenho(o)!.y" :y2="desenho(o)!.y" /></svg>
      <i class="uso"><b :style="{ width: `${parte(o) * 100}%` }" /></i><small class="resto">{{ resto(o) }}</small>
    </section>
  </div>
  <div v-if="aberta" class="veu-acervo" @pointerdown.stop>
    <div ref="caixa" class="caixa-acervo" role="alertdialog" aria-modal="true">
      <form v-if="pedindo" @submit.prevent="senha && pedindo.responder(senha)">
        <h2>{{ pedindo.errada ? "Essa senha não serviu" : "Esse compactado tem senha" }}</h2><p>{{ pedindo.arquivo.slice(pedindo.arquivo.lastIndexOf("\\") + 1) }}</p>
        <input :key="String(pedindo.errada)" v-model="senha" data-foco type="password" autocomplete="off" aria-label="Senha" />
        <div class="botoes"><button type="button" @click="pedindo.responder(null)">Cancelar</button><button class="principal" type="submit" :disabled="!senha">Abrir</button></div>
      </form>
      <template v-else-if="pergunta">
        <h2>{{ pergunta.quantos === 1 ? "Já existe um arquivo com esse nome" : `${inteiro(pergunta.quantos)} arquivos já existem no destino` }}</h2>
        <p>{{ pergunta.nome }}{{ pergunta.quantos > 1 ? ` e mais ${inteiro(pergunta.quantos - 1)}` : "" }}, em {{ amigavel(pergunta.pasta) }}</p>
        <dl><dt>O que está chegando</dt><dd :class="{ novo: pergunta.novo.data > pergunta.antigo.data }">{{ quando(pergunta.novo.data) }}, {{ tamanho(pergunta.novo.tam) }}</dd><dt>O que já está lá</dt><dd :class="{ novo: pergunta.antigo.data > pergunta.novo.data }">{{ quando(pergunta.antigo.data) }}, {{ tamanho(pergunta.antigo.tam) }}</dd></dl>
        <div class="botoes"><button @click="responder(null)">Cancelar</button><button @click="responder('substituir')">Substituir</button><button @click="responder('pular')">Pular</button><button class="principal" data-foco @click="responder('ambos')">Manter os dois</button></div>
      </template>
      <template v-else-if="confirmar">
        <h2>{{ confirmar.titulo }}</h2><p>{{ confirmar.texto }}</p>
        <div class="botoes"><button @click="decidir(false)">Cancelar</button><button class="principal" data-foco @click="decidir(true)">{{ confirmar.botao }}</button></div>
      </template>
      <template v-else-if="falhou">
        <h2>{{ falhou.quantasFalhas === 1 ? "Um item ficou de fora" : `${inteiro(falhou.quantasFalhas)} itens ficaram de fora` }}</h2>
        <ul><li v-for="f in falhou.falhas" :key="f.caminho"><b>{{ f.caminho.slice(f.caminho.lastIndexOf("\\") + 1) || f.caminho }}</b><small>{{ f.motivo }}</small></li></ul>
        <div class="botoes"><button v-if="falhou.falhas.some((f) => /sendo usad|em uso|used by/i.test(f.motivo))" @click="pulsoAbrir(falhou.falhas.find((f) => /sendo usad|em uso|used by/i.test(f.motivo))!.caminho)">Quem está usando?</button><button v-if="falhou.negado" @click="insistir">Tentar como administrador</button><button v-if="falhou.semLixeira" @click="deVez">Apagar de vez</button><button class="principal" data-foco @click="falhou = null">Fechar</button></div>
      </template>
    </div>
  </div>
</template>

<style>
.obras-acervo { position: absolute; z-index: 2; right: 14px; bottom: 40px; display: grid; gap: 8px; width: 350px }
.obras-acervo section { display: grid; grid-template-columns: auto minmax(0, 1fr) 26px 26px; align-items: center; gap: 2px 8px; padding: 10px 10px 10px 14px; border-radius: var(--raio-campo); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 8px 24px #00000059 }
.obras-acervo section > small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--texto-2) }
.obras-acervo button { width: 26px; height: 26px; background: none; box-shadow: none }
.obras-acervo button:hover { background: var(--botao-foco) }
.obras-acervo :is(.uso, .resto) { grid-column: 1 / -1 }
.obras-acervo .uso { height: 6px }
.grafico-obra { grid-column: 1 / -1; width: 100%; height: 64px; margin: 4px 0; border-radius: calc(var(--raio-campo) / 2); background: var(--campo) }
.grafico-obra .area { fill: var(--ligado); opacity: 0.28 }
.grafico-obra .linha { fill: none; stroke: var(--ligado); stroke-width: 1.5; vector-effect: non-scaling-stroke }
.grafico-obra line { stroke: var(--texto-2); stroke-width: 1; stroke-dasharray: 3 3; vector-effect: non-scaling-stroke }
.veu-acervo { position: absolute; z-index: 5; inset: 0; display: grid; place-items: center; background: #00000059 }
.caixa-acervo { display: grid; gap: 10px; width: min(440px, calc(100% - 40px)); padding: 20px; border-radius: min(16px, var(--raio-painel)); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 16px 48px #00000080 }
.caixa-acervo form { display: grid; gap: 10px }
.caixa-acervo input { height: 34px; padding: 0 12px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: var(--raio-campo); user-select: text }
.caixa-acervo input:focus { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.caixa-acervo h2 { font: var(--peso-titulo) var(--letra-titulo)/24px var(--fonte-titulo); overflow-wrap: anywhere }
.caixa-acervo p { color: var(--texto-2); overflow-wrap: anywhere }
.caixa-acervo dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 16px; padding: 10px 12px; border-radius: var(--raio-campo); background: var(--campo) }
.caixa-acervo dt { color: var(--texto-2) }
.caixa-acervo dd { margin: 0; text-align: right }
.caixa-acervo dd.novo { font-weight: 600 }
.caixa-acervo ul { display: grid; gap: 8px; max-height: 220px; margin: 0; padding: 10px 12px; overflow-y: auto; list-style: none; border-radius: var(--raio-campo); background: var(--campo); scrollbar-width: thin }
.caixa-acervo li :is(b, small) { display: block; font-weight: 400; overflow-wrap: anywhere }
.caixa-acervo li small { font-size: var(--letra-2); color: var(--texto-2) }
/* O que o Enter vai apertar, à vista mesmo quando a caixa abriu pelo mouse. */
.caixa-acervo .botoes button:focus { outline: 2px solid var(--ligado); outline-offset: 1px }
.caixa-acervo .botoes { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-top: 4px }
.caixa-acervo .botoes button { width: auto; height: 32px; padding: 0 14px; border-radius: calc(var(--raio-campo) - 2px) }
</style>
