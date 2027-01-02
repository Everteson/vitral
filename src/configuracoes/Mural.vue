<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import Miniatura from "../acervo/Miniatura.vue";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import { descansoFoto, descansoVer, muralEscolher, muralEstado, muralGaleria, muralRiva, type EstadoDoMural, type Galeria } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
import OpcoesMural from "./OpcoesMural.vue";

const pausas = [{ id: "janela", nome: "Janela cheia ou jogo" }, { id: "cheia", nome: "Só jogo" }, { id: "nunca", nome: "Nunca" }], ritmos = [{ id: "15", nome: "15" }, { id: "30", nome: "30" }, { id: "60", nome: "60" }];
const qual = ref(0), estado = ref<EstadoDoMural>(), galeria = ref<Galeria>(), busca = ref(""), erro = ref("");
/** O lugar da tela de bloqueio, ao lado dos monitores. */
const BLOQUEIO = -1;
const c = computed(() => config.value.mural), d = computed(() => config.value.descanso), noBloqueio = computed(() => qual.value === BLOQUEIO);
const atual = computed(() => (noBloqueio.value ? d.value.arquivo : c.value.telas[qual.value] ?? "")), tela = computed(() => estado.value?.telas[qual.value]);
const tempos = [1, 3, 5, 10, 20, 30].map((n) => ({ id: String(n), nome: String(n) }));
const pecas = [{ id: "clima", nome: "Clima" }, { id: "proximo", nome: "Próximo da agenda" }, { id: "musica", nome: "Música tocando" }] as const;
const fotografando = ref(false), feita = ref(false);
async function fotografar() { fotografando.value = true; feita.value = false; erro.value = ""; try { await descansoFoto(); feita.value = true; } catch (e) { erro.value = String(e); } fotografando.value = false; }
const so = ref<"tudo" | "videos" | "cenas" | "paginas">("tudo"), filtros = [{ id: "tudo", nome: "Tudo" }, { id: "videos", nome: "Vídeos" }, { id: "cenas", nome: "Cenas" }, { id: "paginas", nome: "Páginas" }] as const;
const simples = (t: string) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const itens = computed(() => { const t = simples(busca.value.trim()); return (galeria.value?.itens ?? []).filter((i) => (so.value === "tudo" || so.value === (i.cena ? "cenas" : i.pagina ? "paginas" : "videos")) && (!t || simples(i.nome).includes(t))); });
const nome = computed(() => (atual.value ? galeria.value?.itens.find((i) => i.arquivo === atual.value)?.nome ?? atual.value.split("\\").pop() : noBloqueio.value ? "O mesmo da área de trabalho" : "O papel de parede do Windows"));
const olhar = async () => { estado.value = await muralEstado().catch(() => estado.value); };
const listar = async () => { galeria.value = await muralGaleria().catch((e) => { erro.value = String(e); return undefined; }); };
let bate = 0;
onMounted(() => { void olhar(); void listar(); bate = window.setInterval(olhar, 1500); });
onBeforeUnmount(() => clearInterval(bate));
async function por(arquivo: string) {
  if (noBloqueio.value) { erro.value = ""; feita.value = false; return void (await mudar({ descanso: { arquivo } })); }
  const telas = [...c.value.telas]; while (telas.length <= qual.value) telas.push(""); telas[qual.value] = arquivo; erro.value = ""; await mudar({ mural: { telas } }); setTimeout(olhar, 500); }
async function escolher(pasta: boolean) {
  const v = await muralEscolher(pasta).catch((e) => { erro.value = String(e); return null; });
  if (!v) return;
  if (!pasta) return void por(v);
  if (!c.value.pastas.includes(v)) await mudar({ mural: { pastas: [...c.value.pastas, v] } });
  await listar();
}
async function tirar(p: string) { await mudar({ mural: { pastas: c.value.pastas.filter((x) => x !== p) } }); await listar(); }
const situacao = computed(() => tela.value?.erro || { tocando: "Tocando", parado: "Parado: tem uma janela por cima, ou o PC está em repouso", abrindo: "Abrindo", "": "" }[tela.value?.estado ?? ""] || "");
</script>

<template>
  <h2>Mural</h2>
  <Linha chave nome="Papel de parede vivo" sobre="Vídeos, cenas e páginas do Wallpaper Engine, um para cada tela, atrás dos ícones. Desligado, volta o do Windows." :ligada="c.ligado" @trocar="(ligado) => mudar({ mural: { ligado } })" />
  <template v-if="c.ligado">
    <p v-if="estado?.engine" class="nota-mural"><Icone nome="aviso" :tamanho="14" />O Wallpaper Engine também está aberto e continua gastando por baixo. Feche ele pela bandeja quando se acostumar com o Mural.</p>
    <Linha v-if="estado?.riva" nome="O RivaTuner escreve em cima do vídeo" sobre="Ele toma o Mural por um jogo. Dá para pedir que ignore o Vitral. O Windows pede a sua aprovação uma vez."><button class="com-texto" @click="muralRiva().then(olhar, (e) => (erro = String(e)))"><Icone nome="cadeado" :tamanho="14" />Ignorar</button></Linha>
    <div v-if="estado" class="telas-mural" role="radiogroup" aria-label="Tela"><button v-for="(t, i) in estado.telas" :key="i" role="radio" :aria-checked="qual === i" @click="qual = i"><Icone nome="monitor" />{{ i ? `Tela ${i + 1}` : "Tela principal" }}<small>{{ t.largura }} × {{ t.altura }}</small></button><button role="radio" :aria-checked="noBloqueio" @click="qual = BLOQUEIO"><Icone nome="cadeado" />Bloqueio</button></div>
    <div class="linha-opcao atual-mural"><span><b>{{ nome }}</b><small v-if="atual && situacao">{{ situacao }}</small></span><button v-if="atual" class="com-texto" @click="por('')">Tirar</button><button class="com-texto" @click="escolher(false)">Escolher arquivo</button></div>
    <OpcoesMural :arquivo="atual" />
    <template v-if="noBloqueio">
      <Linha chave nome="Tela de descanso no seu tema" sobre="Com o PC parado, ou ao clicar em Bloquear no Vitral, aparece este papel de parede com a hora e os cartões. Ela ocupa o lugar da proteção de tela do Windows." :ligada="d.ligado" @trocar="(ligado) => mudar({ descanso: { ligado } })" />
      <template v-if="d.ligado">
        <Escolha nome="Aparece depois de, em minutos" :valor="String(d.minutos)" :opcoes="tempos" @trocar="(m) => mudar({ descanso: { minutos: +m } })" />
        <Linha chave nome="Pedir a senha ao voltar" sobre="Quem tranca e pede a senha é o Windows. A tela da senha é dele, e o Win + L vai direto para ela." :ligada="d.senha" @trocar="(senha) => mudar({ descanso: { senha } })" />
        <Linha v-for="p in pecas" :key="p.id" chave :nome="p.nome" :ligada="d[p.id]" @trocar="(v) => mudar({ descanso: { [p.id]: v } })" />
      </template>
      <Linha nome="Ver como fica" sobre="Mostra agora, sem trancar. Mexa no mouse para sair."><button class="com-texto" @click="descansoVer().catch((e) => (erro = String(e)))">Mostrar</button></Linha>
      <Linha nome="Foto atrás da senha" :sobre="feita ? 'Pronto: a tela de senha do Windows já está com ela.' : 'Lá o Windows só aceita uma imagem parada. Tira uma deste papel de parede e troca a que estiver na sua tela de bloqueio.'"><button class="com-texto" :disabled="fotografando" @click="fotografar">{{ fotografando ? "Tirando…" : "Usar" }}</button></Linha>
    </template>
    <p v-if="erro" class="nota-mural">{{ erro }}</p>

    <h3>Galeria</h3>
    <div class="filtros-mural" role="radiogroup" aria-label="Mostrar"><button v-for="f in filtros" :key="f.id" role="radio" :aria-checked="so === f.id" @click="so = f.id">{{ f.nome }}</button></div>
    <label v-if="(galeria?.itens.length ?? 0) > 8" class="busca-mural"><Icone nome="busca" :tamanho="14" /><input v-model="busca" type="text" spellcheck="false" placeholder="Procurar" aria-label="Procurar na galeria" /></label>
    <div class="grade-mural"><button v-for="i in itens" :key="i.arquivo" :aria-pressed="i.arquivo === atual" :title="i.nome" @click="por(i.arquivo)"><Miniatura :caminho="i.mini" :marca="0" :icone="`exe:${i.arquivo}`" :lado="200" /><span>{{ i.nome }}</span></button></div>
    <p v-if="galeria" class="nota-mural">{{ galeria.itens.length ? "" : "Nada por aqui ainda. Adicione uma pasta sua. " }}{{ galeria.cenas ? `${galeria.cenas} cenas ficaram de fora: elas usam peças da instalação do Wallpaper Engine. ` : "" }}</p>
    <Linha nome="Minhas pastas" sobre="Os vídeos delas entram na galeria. Os do Wallpaper Engine que você já baixou entram sozinhos."><button class="com-texto" @click="escolher(true)">Adicionar</button></Linha>
    <Linha v-for="p in c.pastas" :key="p" :nome="p.split('\\').pop() || p" :sobre="p"><button class="com-texto" @click="tirar(p)">Tirar</button></Linha>

    <h3>Como toca</h3>
    <Escolha nome="Parar com" sobre="Parado, fica o último quadro e quase não gasta. Com a tela apagada, bloqueada ou economizando bateria ele sempre para." :valor="c.pausar" :opcoes="pausas" @trocar="(pausar) => mudar({ mural: { pausar } })" />
    <Escolha nome="Quadros por segundo, no máximo" sobre="Numa cena, menos quadros gastam menos. Num vídeo quase não muda: a placa lê ele inteiro." :valor="String(c.quadros)" :opcoes="ritmos" @trocar="(q) => mudar({ mural: { quadros: +q } })" />
    <Linha chave nome="Encher a tela" sobre="Corta as sobras quando o vídeo tem outra forma. Desligado, ele cabe inteiro, com faixas pretas." :ligada="c.encher" @trocar="(encher) => mudar({ mural: { encher } })" />
    <Linha chave nome="Internet nas páginas" sobre="Algumas mostram o tempo ou buscam imagens. Sem ela, a página só usa o que já veio na pasta dela." :ligada="c.internet" @trocar="(internet) => mudar({ mural: { internet } })" />
    <Linha chave nome="Som" sobre="Só o da primeira tela que tiver algo tocando." :ligada="c.som" @trocar="(som) => mudar({ mural: { som } })" />
    <Linha v-if="c.som" nome="Volume"><input type="range" min="0" max="1" step="0.05" :value="c.volume" aria-label="Volume do vídeo" @change="mudar({ mural: { volume: +($event.target as HTMLInputElement).value } })" /></Linha>
  </template>
</template>

<style>
.atual-mural { gap: 8px }
.atual-mural > span { flex: 1; min-width: 0 }
.nota-mural { display: flex; align-items: center; gap: 8px; margin: 8px 2px; font-size: var(--letra-2); line-height: 18px; color: var(--texto-2) }
.nota-mural svg { flex: none }
.telas-mural { display: flex; gap: 6px; margin: 10px 0 6px }
.telas-mural button { display: flex; flex: 1; align-items: center; justify-content: center; gap: 8px; width: auto; height: 38px; border-radius: var(--raio-campo) }
.telas-mural small { font-size: var(--letra-2); opacity: 0.75 }
.telas-mural [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.filtros-mural { display: flex; gap: 6px; margin-bottom: 8px }
.filtros-mural button { width: auto; height: 30px; padding: 0 14px; border-radius: var(--raio-campo) }
.filtros-mural [aria-checked="true"] { background: var(--ligado); color: var(--no-ligado); text-shadow: none }
.busca-mural { display: flex; align-items: center; gap: 8px; height: 34px; margin-bottom: 8px; padding: 0 12px; border-radius: var(--raio-campo); background: var(--campo) }
.busca-mural:focus-within { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.config .busca-mural input:focus-visible { outline: 0 }
.busca-mural input::placeholder { color: var(--texto-2) }
.busca-mural input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; font: inherit; color: var(--texto) }
.grade-mural { display: grid; grid-template-columns: repeat(auto-fill, minmax(124px, 1fr)); gap: 4px; max-height: max(320px, calc(100vh - 330px)); overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--apagado) transparent }
.grade-mural button { position: relative; display: block; width: 100%; height: auto; aspect-ratio: 1; padding: 0; overflow: hidden; border-radius: 6px; background: var(--campo); box-shadow: none }
.grade-mural .miniatura-arquivo { width: 100% !important; height: 100% !important }
.grade-mural .miniatura-arquivo canvas { width: 100%; height: 100%; min-height: 0; border-radius: 0; object-fit: cover; box-shadow: none }
.grade-mural button > span:last-child { position: absolute; inset: auto 0 0; display: -webkit-box; overflow: hidden; padding: 5px 6px; -webkit-box-orient: vertical; -webkit-line-clamp: 2; background: rgb(0 0 0 / 0.58); font-size: var(--letra-2); line-height: 15px; text-align: center; color: #fff; text-shadow: none }
.grade-mural button::after { position: absolute; inset: 0; border-radius: inherit; content: ""; pointer-events: none }
.grade-mural button:hover::after, .grade-mural button:focus-visible::after { box-shadow: inset 0 0 0 2px rgb(255 255 255 / 0.55) }
.grade-mural [aria-pressed="true"]::after { box-shadow: inset 0 0 0 3px var(--ligado) !important }
</style>
