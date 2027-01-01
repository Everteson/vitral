<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { apagar, carregar, chave, corDe, criar, dica, doDia, eventos, lerDia, lerHora, maiuscula, nomeDoDia, notas, olhar, seguir, type Item } from "../agenda/notas";
import { esperar, usarPainel } from "../cartoes";
import Icone from "../Icone.vue";

const raiz = ref<HTMLElement>(), campo = ref<HTMLInputElement>();
usarPainel(raiz);
seguir(); void esperar(carregar()); olhar();
onMounted(() => window.setTimeout(() => campo.value?.focus(), 400));

const texto = ref(""), dia = ref(""), hora = ref(""), erro = ref("");
const hoje = chave(new Date());
const grupos = computed(() => {
  const dias = new Set(notas.value.map((n) => n.dia)), d = new Date();
  // Os eventos entram por duas semanas: mais do que isso é com o calendário.
  for (let i = 0; i < 14; i++, d.setDate(d.getDate() + 1)) { const c = chave(d); if (eventos.value.some((e) => e.dia <= c && e.ateDia >= c)) dias.add(c); }
  // Os dias que já passaram ficam no fim, do mais novo para o mais velho.
  const ordem = [...dias].sort(), v = [...ordem.filter((c) => c >= hoje), ...ordem.filter((c) => c < hoje).reverse()];
  return v.map((dia): { dia: string; nome: string; antiga: boolean; notas: Item[] } => ({ dia, nome: maiuscula(nomeDoDia(dia)), antiga: dia < hoje, notas: doDia(notas.value, dia < hoje ? [] : eventos.value, dia) }));
});
/** Mostra o que entendeu do dia digitado, antes de salvar. */
const entendi = computed(() => { const d = lerDia(dia.value); return dia.value.trim() && d ? maiuscula(nomeDoDia(d)) : ""; });
async function salvar() {
  const t = texto.value.trim(), d = lerDia(dia.value), h = lerHora(hora.value);
  erro.value = d === null ? "Dia inválido. Exemplos: amanhã, sexta, 28/12." : h === null ? "Hora inválida. Exemplo: 14:30." : "";
  if (!t || d === null || h === null) return;
  try { await criar(d, h, t); texto.value = dia.value = hora.value = ""; campo.value?.focus(); } catch (e) { erro.value = `Não salvou: ${e}`; }
}
</script>

<template>
  <div ref="raiz" class="coluna" @contextmenu.prevent>
    <article class="notas placa" data-cartao>
      <h1>{{ eventos.length ? "Notas e agenda" : "Notas" }}</h1>
      <form @submit.prevent="salvar">
        <input ref="campo" v-model="texto" class="inteiro" type="text" maxlength="200" placeholder="O que é para lembrar?" aria-label="Nota" />
        <input v-model="dia" type="text" maxlength="12" placeholder="Hoje" aria-label="Dia" />
        <input v-model="hora" type="text" maxlength="5" placeholder="Hora" aria-label="Hora" />
        <button aria-label="Salvar nota"><Icone nome="mais" /></button>
      </form>
      <p v-if="erro || entendi" class="fraco">{{ erro || entendi }}</p>
      <div v-if="grupos.length" class="lista-notas">
        <section v-for="g in grupos" :key="g.dia" :class="{ antiga: g.antiga }">
          <h2>{{ g.nome }}</h2>
          <p v-for="n in g.notas" :key="n.chave" :title="n.evento && dica(n)"><i v-if="n.evento" class="da-agenda" :style="{ background: corDe(n.evento.cor) }" /><time v-if="n.hora">{{ n.hora }}</time><span>{{ n.texto }}</span><button v-if="n.nota !== undefined" :aria-label="`Apagar ${n.texto}`" @click="apagar(n.nota)"><Icone nome="fechar" :tamanho="12" /></button></p>
        </section>
      </div>
      <p v-else class="fraco">Nenhuma nota ainda.</p>
    </article>
  </div>
</template>

<style>
.notas { display: flex; flex-direction: column; padding: 12px }
.coluna .placa.notas { flex: 0 1 auto }
.notas h1 { flex: none; padding: 0 6px; font: var(--peso-titulo) var(--letra-titulo)/28px var(--fonte-titulo) }
.notas form { display: grid; flex: none; grid-template-columns: 1fr 76px 34px; gap: 4px; margin-top: 6px }
.notas .inteiro { grid-column: 1 / -1 }
.notas input { min-width: 0; height: 34px; padding: 0 10px; border: 0; outline: 0; font: inherit; color: var(--texto); background: var(--campo); border-radius: var(--raio-campo); user-select: text }
.notas input::placeholder { color: var(--texto-2) }
.notas input:focus { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.notas form button { width: 34px; height: 34px; border-radius: var(--raio-campo) }
.notas > .fraco { flex: none; padding: 8px 6px 2px }
.lista-notas { min-height: 0; margin-top: 8px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.lista-notas h2 { padding: 4px 6px; font-size: var(--letra-2); font-weight: 500; color: var(--texto-2) }
.lista-notas p { display: flex; align-items: flex-start; gap: 10px; padding: 7px 4px 7px 10px; line-height: 20px; background: var(--campo); border-radius: var(--raio-campo) }
.lista-notas p + p { margin-top: 3px }
.lista-notas section + section { margin-top: 6px }
.lista-notas time { flex: none; color: var(--texto-2); font-variant-numeric: tabular-nums }
.lista-notas span { flex: 1; min-width: 0; overflow-wrap: anywhere; user-select: text }
.lista-notas button { flex: none; width: 24px; height: 20px; background: none; box-shadow: none }
.lista-notas button:hover { background: var(--botao-foco) }
.lista-notas .antiga { opacity: 0.6 }
</style>
