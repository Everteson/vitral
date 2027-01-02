<script setup lang="ts">
// Barra de cima: energia e notas à esquerda; rede, som, hora e avisos à direita. A ilha e o microfone ficam no meio, em outra janela.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { carregar, chave, doDia, eventos, notas } from "../agenda/notas";
import { animarVidro, estiloDe } from "../cartoes";
import { config } from "../config";
import { opcoesEnergia, type Acao } from "../energia";
import Icone from "../Icone.vue";
import { iconeRede, semSom, sobreRede, sobreSom } from "../indicadores";
import { energiaMudar, mostrarJanela, ouvir, painelAlternar, paginaAbrir, somMudar, topoLer, type EstadoTopo } from "../ponte";
import { suave } from "../suave";
import { tema } from "../temas";

// Mesma conta de `ALTURA` em `src-tauri/src/topo.rs`.
const MARGEM = 12, TOPO = 8, ALTURA = 36;
const tela = ref(innerWidth), perto = ref(false), energia = ref(false);
const esquerda = ref<HTMLElement>(), direita = ref<HTMLElement>(), larguras = ref([90, 160]);
const visivel = computed(() => config.value.topo.fixa || perto.value);
const cartoes = computed(() => {
  const y = visivel.value ? TOPO : -ALTURA - TOPO, r = tema.value.raioFechada, [e, d] = larguras.value;
  return [{ x: MARGEM, y, w: e, h: ALTURA, r }, { x: tela.value - MARGEM - d, y, w: d, h: ALTURA, r }];
});
animarVidro(cartoes);

const medida = new ResizeObserver(() => { larguras.value = [esquerda.value?.offsetWidth ?? 90, direita.value?.offsetWidth ?? 160]; });
const medirTela = () => (tela.value = innerWidth);
let saindo = 0, bate = 0, volta = 0, mexeu = -Infinity, sumindo = 0, fechando = 0;
onMounted(() => {
  for (const e of [esquerda.value, direita.value]) if (e) medida.observe(e);
  addEventListener("resize", medirTela);
  ouvir("perto", (chegou) => { clearTimeout(saindo); if (chegou) perto.value = true; else saindo = window.setTimeout(() => (perto.value = false), 700); });
  ouvir("avisos-mudou", (n) => { if (estado.value) estado.value.avisos = n; });
  void mostrarJanela();
});
onBeforeUnmount(() => { medida.disconnect(); removeEventListener("resize", medirTela); [saindo, sumindo, fechando].forEach(clearTimeout); clearInterval(bate); });

const estado = ref<EstadoTopo>(), hora = ref(""), dia = ref("");
async function ler() { const e = await topoLer().catch(() => undefined); if (e && performance.now() - mexeu > 900) estado.value = e; }
function tique() {
  const d = new Date();
  hora.value = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  dia.value = d.toLocaleDateString("pt-BR", { weekday: "short", day: "numeric" }).replace(".", "");
  if (volta++ % 2 === 0) void ler();
}
// Escondida, não lê nada.
watch(visivel, (v) => {
  clearInterval(bate); volta = 0;
  if (!v) { energia.value = false; return; }
  tique(); void carregar();
  bate = window.setInterval(tique, 1000);
}, { immediate: true });

const deHoje = computed(() => { const h = hora.value; return h ? doDia(notas.value, eventos.value, chave(new Date())).length : 0; });

/** A roda muda o volume e o botão do meio cala, como na barra do Windows. O número aparece só enquanto mexe. */
const numero = ref(false), mandarVolume = suave((v: number) => somMudar({ volume: v, mudo: false }));
function mostrarNumero() { mexeu = performance.now(); numero.value = true; clearTimeout(sumindo); sumindo = window.setTimeout(() => (numero.value = false), 1200); }
function rolar(e: WheelEvent) {
  if (estado.value?.volume == null) return;
  mostrarNumero();
  estado.value.volume = Math.min(1, Math.max(0, estado.value.volume - Math.sign(e.deltaY) * 0.02)); estado.value.mudo = false;
  void mandarVolume(estado.value.volume);
}
function calar() { if (!estado.value) return; mexeu = performance.now(); estado.value.mudo = !estado.value.mudo; void somMudar({ mudo: estado.value.mudo }); }

function escolher(a: Acao) { energia.value = false; void energiaMudar(a); }
const ficar = () => clearTimeout(fechando);
const esperarFechar = () => { fechando = window.setTimeout(() => (energia.value = false), 2500); };
</script>

<template>
  <main class="topo" :inert="!visivel" @contextmenu.prevent>
    <section class="grupo-topo placa anda" :style="estiloDe(cartoes[0])" @mouseenter="ficar" @mouseleave="esperarFechar">
      <div ref="esquerda">
        <button :aria-expanded="energia" aria-label="Energia" :title="energia ? 'Fechar' : 'Bloquear, suspender, reiniciar ou desligar'" @click="energia = !energia"><Icone :nome="energia ? 'fechar' : 'sair'" :tamanho="energia ? 12 : 16" /></button>
        <template v-if="energia">
          <button @click="escolher('bloquear')"><Icone nome="cadeado" :tamanho="14" />Bloquear</button>
          <button v-for="o in opcoesEnergia" :key="o.acao" @click="escolher(o.acao)"><Icone :nome="o.icone" :tamanho="14" />{{ o.nome }}</button>
        </template>
        <button v-else title="Abrir as notas" @click="painelAlternar('notas')"><Icone nome="tarefa" :tamanho="14" />{{ deHoje ? `${deHoje} hoje` : "Notas" }}</button>
      </div>
    </section>

    <section class="grupo-topo placa anda" :style="estiloDe(cartoes[1])">
      <div ref="direita">
        <button v-if="estado?.bluetooth != null" :class="{ fraco: !estado.bluetooth }" :title="`Bluetooth ${estado.bluetooth ? 'ligado' : 'desligado'}`" aria-label="Bluetooth" @click="paginaAbrir('bluetooth')"><Icone nome="bluetooth" /></button>
        <button v-if="estado?.bateria" :title="estado.bateria.carregando ? 'Na tomada' : 'Na bateria'" @click="painelAlternar('energia')"><Icone nome="bateria" :tamanho="18" />{{ estado.bateria.nivel }}%</button>
        <button aria-label="Painel rápido" :title="`${sobreRede(estado)}. ${sobreSom(estado)}`" @click="painelAlternar('rapido')" @wheel.prevent="rolar" @auxclick.prevent="$event.button === 1 && calar()">
          <Icone :nome="iconeRede(estado)" /><Icone :nome="semSom(estado) ? 'mudo' : 'volume'" /><span v-if="numero" class="numero">{{ Math.round((estado?.volume ?? 0) * 100) }}</span>
        </button>
        <i class="risco" />
        <button title="Abrir a agenda" @click="painelAlternar('agenda')"><span class="dia">{{ dia }}</span><b>{{ hora }}</b></button>
        <button class="sino" :aria-label="estado?.avisos ? `Notificações: ${estado.avisos}` : 'Notificações'" title="Notificações" @click="painelAlternar('avisos')"><Icone :nome="config.ilha.silencio ? 'silencio' : 'aviso'" /><small v-if="estado?.avisos">{{ Math.min(estado.avisos, 99) }}</small></button>
      </div>
    </section>
  </main>
</template>

<style>
.grupo-topo > div { position: absolute; top: 0; display: flex; align-items: center; gap: 2px; width: max-content; height: 36px; padding: 0 5px; font-size: var(--letra); white-space: nowrap }
.grupo-topo:last-child > div { right: 0 }
.grupo-topo button { display: flex; align-items: center; justify-content: center; gap: 8px; width: auto; min-width: 28px; height: 26px; padding: 0 8px; border-radius: var(--raio-chave); background: none }
.grupo-topo button:hover, .grupo-topo [aria-expanded="true"] { background: var(--botao-foco) }
.grupo-topo button.fraco { opacity: 0.5 }
.grupo-topo b { font-weight: 600 }
.grupo-topo :is(b, .numero, small) { font-variant-numeric: tabular-nums }
.grupo-topo .dia { color: var(--texto-2) }
.risco { flex: none; width: 1px; height: 16px; margin: 0 4px; background: var(--apagado) }
.sino small { min-width: 16px; height: 16px; padding: 0 4px; font-size: 11px; line-height: 16px; text-align: center; border-radius: var(--raio-chave); background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.sino:has(small) { gap: 5px }
</style>
