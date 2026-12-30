<script setup lang="ts">
// O miolo de uma aba: o Início, a lista, o resultado de uma busca, ou por que não deu. Com a janela dividida são dois.
import { computed, ref } from "vue";
import Icone from "../Icone.vue";
import { atualId, buscar, ler, LIXEIRA, pararBusca, passo, PC, quantos, REDE, semLugar, semPasta, type Aba } from "./abas";
import Inicio from "./Inicio.vue";
import Itens from "./Itens.vue";
import { inteiro } from "./pasta";
const props = defineProps<{ aba: Aba; nome: string }>();
const emit = defineEmits<{ lugar: [e: MouseEvent, caminho: string]; arquivo: [e: MouseEvent, caminho: string]; item: [e: MouseEvent, i: number] }>();
const itens = ref<InstanceType<typeof Itens>>(), caminho = computed(() => passo(props.aba).caminho), busca = computed(() => passo(props.aba).busca), achou = computed(() => (props.aba.pasta?.achados ? props.aba.pasta.n : 0));
const vazio = computed(() => busca.value ? `Nada com "${busca.value}" ${semPasta(caminho.value) ? "no PC inteiro" : "aqui dentro"}.` : props.aba.filtro ? `Nada com "${props.aba.filtro}" nesta pasta.` : caminho.value === LIXEIRA ? "A Lixeira está vazia." : caminho.value === REDE ? "Nenhum PC apareceu na rede." : "Esta pasta está vazia.");
defineExpose({ tecla: (e: KeyboardEvent) => itens.value?.tecla(e) ?? false, focar: () => itens.value?.focar() });
</script>

<template>
  <section class="painel-acervo" @pointerdown.capture="atualId = aba.id">
    <Inicio v-if="semPasta(caminho) && !busca" :key="caminho === PC ? 1 : 0" :aba="aba" @menu="(e, c) => emit('lugar', e, c)" @arquivo="(e, c) => emit('arquivo', e, c)" />
    <div v-else-if="aba.erro" class="vazio"><Icone nome="pasta" :tamanho="40" /><p>{{ aba.erro }}</p><button class="principal" @click="ler(aba)">Tentar de novo</button></div>
    <template v-else>
      <div v-if="busca" class="faixa-busca"><b>{{ inteiro(achou) }} {{ achou === 1 ? "achado" : "achados" }}</b><span>{{ semPasta(caminho) ? `"${busca}" no PC inteiro` : `"${busca}" em ${nome} e nas pastas de dentro` }}</span><template v-if="aba.lendo"><i class="procurando" /><button @click="pararBusca">Parar</button></template></div>
      <Itens ref="itens" :aba="aba" @menu="(e, i) => emit('item', e, i)" />
      <div v-if="aba.lendo && !quantos(aba)" class="vazio sobre"><p>{{ busca ? "Procurando…" : caminho === REDE ? "Procurando os PCs da rede…" : "Lendo a pasta…" }}</p></div>
      <div v-else-if="aba.pasta && !quantos(aba)" class="vazio sobre"><Icone nome="pasta" :tamanho="40" /><p>{{ vazio }}</p><button v-if="aba.filtro && !busca && !semLugar(caminho)" class="principal" @click="buscar(aba, aba.filtro)">Buscar nas pastas de dentro</button></div>
    </template>
  </section>
</template>

<style>
.painel-acervo { position: relative; min-width: 0; min-height: 0; container: painel / inline-size }
.painel-acervo:has(> .faixa-busca) { display: grid; grid-template-rows: auto minmax(0, 1fr) }
.faixa-busca { display: flex; align-items: center; gap: 10px; min-width: 0; height: 34px; padding: 0 16px; border-bottom: 1px solid var(--separador) }
.faixa-busca b { flex: none }
.faixa-busca span { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--texto-2) }
.faixa-busca button { width: auto; height: 24px; margin-left: auto; padding: 0 12px; border-radius: calc(var(--raio-campo) / 2) }
.procurando { flex: none; width: 60px; height: 3px; overflow: hidden; border-radius: var(--raio-chave); background: var(--apagado) }
.procurando::before { content: ""; display: block; width: 40%; height: 100%; border-radius: inherit; background: var(--ligado); animation: procurando 1.1s ease-in-out infinite alternate }
@keyframes procurando { to { transform: translateX(150%) } }
@media (prefers-reduced-motion: reduce) { .procurando::before { animation: none } }
</style>
