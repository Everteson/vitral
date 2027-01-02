<script setup lang="ts">
// Alt + Tab. Quem sabe das teclas e das janelas é o Rust (`alternador.rs`); aqui se arruma e se desenha. A imagem de cada janela é o Windows quem pinta por cima; o ícone embaixo dela só aparece se ele não tiver nenhuma.
import { computed, nextTick, onMounted, ref } from "vue";
import { usarPainel } from "../cartoes";
import IconeApp from "../IconeApp.vue";
import { alternarArrumada, alternarEscolher, alternarIr, alternarMiniaturas, alternarTocar, ouvir, type Opcao } from "../ponte";
import { arrumar, vizinho } from "./arrumar";

const raiz = ref<HTMLElement>(), lista = ref<Opcao[]>([]), atual = ref(0), rolo = ref(false);
const medir = usarPainel(raiz, true);
const medida = computed(() => arrumar(lista.value.map((o) => o.proporcao), innerWidth - 32, innerHeight - 32));
const imagens = () => [...(raiz.value?.querySelectorAll<HTMLElement>(".miniatura") ?? [])];

onMounted(() => {
  ouvir("alternar", async ([l, a, vez, noRolo]) => {
    lista.value = l; atual.value = a;
    if (!l.length) return;
    rolo.value = noRolo;
    await nextTick(); await medir();
    if (noRolo) return void alternarArrumada(vez);
    void alternarMiniaturas(vez, imagens().map((e, i) => { const r = e.getBoundingClientRect(); return { h: l[i].h, x: r.x, y: r.y, w: r.width, a: r.height }; }));
  });
  ouvir("alternar-atual", (a) => (atual.value = a));
  ouvir("alternar-seta", ([dx, dy]) => rolo.value ? andar(dx || dy) : void alternarIr(vizinho([...raiz.value!.querySelectorAll<HTMLElement>(".opcao")].map((e) => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; }), atual.value, dx, dy)));
});
function andar(d: number) { const n = lista.value.length; if (n) void alternarIr((atual.value + Math.sign(d) + n) % n); }
let rodou = 0;
function rodar(e: WheelEvent) { if (!rolo.value || e.timeStamp - rodou < 70) return; rodou = e.timeStamp; andar(e.deltaY); }
const tocar = (e: MouseEvent) => { if (rolo.value) void alternarTocar(e.clientX * devicePixelRatio, e.clientY * devicePixelRatio); };
const escolhida = computed(() => lista.value[atual.value]);
/** O mouse parado embaixo da tela quando ela abre não escolhe nada; só depois de mexer. */
function apontar(e: PointerEvent, i: number) { if ((e.movementX || e.movementY) && i !== atual.value) void alternarIr(i); }
</script>

<template>
  <div ref="raiz" class="alternar" :class="{ rolo }" @contextmenu.prevent @wheel.passive="rodar" @click="tocar">
    <article v-if="rolo" class="placa nome-rolo" data-cartao><template v-if="escolhida"><IconeApp :id="escolhida.app" :tamanho="22" /><b>{{ escolhida.titulo || escolhida.nome }}</b></template></article>
    <article v-else class="janelas-abertas placa" data-cartao>
      <button v-for="(o, i) in lista" :key="o.h" class="opcao" :class="{ atual: i === atual }" :style="{ width: `${medida.larguras[i] + 20}px` }" @pointermove="apontar($event, i)" @click="alternarEscolher(i)">
        <span class="nome-janela"><IconeApp :id="o.app" :tamanho="18" /><b>{{ o.titulo || o.nome }}</b></span>
        <span class="miniatura" :style="{ height: `${medida.altura}px` }"><IconeApp :id="o.app" :tamanho="48" /></span>
      </button>
    </article>
  </div>
</template>

<style>
.alternar { display: grid; place-items: center; height: 100%; padding: 16px; font-size: var(--letra); text-shadow: var(--sombra-texto) }
.alternar .placa { position: relative; display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; max-width: 100%; padding: 8px; border-radius: var(--raio-painel); --placa: var(--placa-cheia) }
.alternar.rolo { place-items: end center; padding: 0 0 5vh; background: #0b081373 }
.alternar .nome-rolo { flex-wrap: nowrap; align-items: center; gap: 10px; width: 420px; height: 44px; padding: 0 18px }
.nome-rolo b { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.opcao { display: flex; flex-direction: column; align-items: stretch; flex: none; height: auto; padding: 0 10px 10px; border-radius: calc(var(--raio-painel) - 6px); background: none }
.opcao:active { scale: none }
.opcao:hover { background: var(--campo) }
.opcao.atual { background: var(--botao-foco); box-shadow: inset 0 0 0 2px var(--ligado) }
.nome-janela { display: flex; flex: none; align-items: center; gap: 8px; width: 100%; min-width: 0; height: 34px }
.nome-janela b { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500 }
.miniatura { display: grid; place-items: center; width: 100%; background: var(--campo) }
</style>
