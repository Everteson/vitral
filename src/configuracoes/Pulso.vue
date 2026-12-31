<script setup lang="ts">
import { onMounted, ref } from "vue";
import { config, mudar } from "../config";
import Icone from "../Icone.vue";
import { pulsoAbrir, pulsoAdmin, pulsoAdminMudar, pulsoApagar, pulsoGerenteMudar, pulsoGuardado, type EstadoAdmin } from "../ponte";
import Escolha from "./Escolha.vue";
import Linha from "./Linha.vue";
const dias = [{ id: "7", nome: "7 dias" }, { id: "30", nome: "30 dias" }, { id: "90", nome: "90 dias" }], tem = ref(""), certeza = ref(false);
const ler = async () => { const g = await pulsoGuardado().catch(() => undefined); tem.value = g?.dias ? `${(g.bytes / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} MB guardados, desde ${new Date(g.desde! * 1000).toLocaleDateString("pt-BR")}.` : "Nada guardado ainda."; };
const admin = ref<EstadoAdmin>(), mexendo = ref(false), errou = ref("");
const olhar = async () => { admin.value = await pulsoAdmin().catch(() => undefined); };
async function trocar(ligado: boolean) { mexendo.value = true; errou.value = ""; await pulsoAdminMudar(ligado).catch((e) => (errou.value = String(e))); await olhar(); mexendo.value = false; }
const trocando = ref(false), naoTrocou = ref("");
async function gerente(ligado: boolean) { trocando.value = true; naoTrocou.value = ""; await pulsoGerenteMudar(ligado).catch((e) => (naoTrocou.value = String(e))); await olhar(); trocando.value = false; }
const doOutro = () => admin.value?.gerente.replace(/^"?.*\\([^\\"]+?)(\.exe)?"?( .*)?$/i, "$1") ?? "";
onMounted(() => { void ler(); void olhar(); });
async function apagar() { if (!certeza.value) return void (certeza.value = true); certeza.value = false; await pulsoApagar().catch((e) => (tem.value = String(e))); await ler(); }
</script>

<template>
  <h2>Pulso</h2>
  <Linha nome="Gerenciador de tarefas" sobre="Quem está aberto, quanto pesa, em que porta, e quem não deixa apagar um arquivo."><button class="com-texto" @click="pulsoAbrir()">Abrir</button></Linha>
  <Linha chave nome="Abrir com Ctrl + Shift + Esc" sobre="No lugar do Gerenciador do Windows, que continua no Ctrl + Alt + Del. Em tela cheia a tecla é do Windows." :ligada="config.pulso.tecla" @trocar="(tecla) => mudar({ pulso: { tecla } })" />
  <h3>Modo administrador</h3>
  <Linha nome="Ver e mexer em tudo" :sobre="errou || (admin?.instalado ? (admin.velho ? 'Ligado, mas o serviço é de uma versão anterior. Atualize para ter o que é novo.' : admin.respondendo ? `Ligado. ${config.pulso.sensores ? 'O serviço fica rodando por causa da temperatura, mas com o Pulso fechado só lê isso.' : 'O serviço só roda enquanto o Pulso está aberto.'}` : 'Instalado, mas não respondeu.') : 'Rede e disco de cada programa, temperatura do processador, e encerrar programas de administrador sem perguntar de novo.')">
    <div class="dois-botoes"><button v-if="admin?.velho || (admin?.instalado && !admin.respondendo)" class="com-texto" :disabled="mexendo" @click="trocar(true)"><Icone nome="cadeado" :tamanho="14" />Atualizar</button><button class="com-texto" :disabled="mexendo || !admin" @click="trocar(!admin?.instalado)"><Icone nome="cadeado" :tamanho="14" />{{ mexendo ? "Esperando" : admin?.instalado ? "Desligar" : "Ligar" }}</button></div>
  </Linha>
  <p class="nota-pulso">O Windows pede a sua aprovação uma vez, para instalar um serviço. Ele só mede e só encerra, suspende ou muda a prioridade de programas. Qualquer programa da sua conta pode pedir isso a ele, então ligue só se confia no que usa.{{ admin && !admin.driver ? " A temperatura do processador precisa também do driver PawnIO, que se instala à parte, em pawnio.eu." : "" }}</p>
  <Linha v-if="admin?.instalado" chave nome="Temperatura com o Pulso fechado" sobre="A do processador, na dashboard e no histórico. O serviço fica rodando o tempo todo." :ligada="config.pulso.sensores" @trocar="(sensores) => mudar({ pulso: { sensores } })" />
  <Linha v-if="admin?.instalado" nome="No lugar do Gerenciador do Windows" :sobre="naoTrocou || (admin.gerente && admin.gerente !== 'nosso' ? `O ${doOutro()} já faz isso. Desligue nele primeiro.` : admin.gerente ? 'O Ctrl + Alt + Del, a barra e qualquer atalho abrem o Pulso. Se ele não aparecer em 6 segundos, abre o do Windows.' : 'Também no Ctrl + Alt + Del e na barra. Alguns antivírus estranham essa troca, porque vírus também a usam.')">
    <button class="com-texto" :disabled="trocando || (!!admin.gerente && admin.gerente !== 'nosso')" @click="gerente(admin.gerente !== 'nosso')"><Icone nome="cadeado" :tamanho="14" />{{ trocando ? "Esperando" : admin.gerente === "nosso" ? "Desligar" : "Ligar" }}</button>
  </Linha>
  <h3>Histórico</h3>
  <Linha chave nome="Anotar o que pesa" sobre="A cada 5 segundos, os totais e os 20 programas que mais pesavam, só pelo nome. Também com a janela fechada, e só neste PC." :ligada="config.pulso.historico" @trocar="(historico) => mudar({ pulso: { historico } }).then(ler)" />
  <Escolha v-if="config.pulso.historico" nome="Guardar por" :valor="String(config.pulso.dias)" :opcoes="dias" @trocar="(d) => mudar({ pulso: { dias: +d } })" />
  <Linha nome="Apagar o histórico" :sobre="tem"><button class="com-texto" @click="apagar">{{ certeza ? "Apagar mesmo?" : "Apagar" }}</button></Linha>
</template>

<style>
.nota-pulso { margin: 6px 2px 14px; font-size: var(--letra-2); line-height: 18px; color: var(--texto-2) }
.dois-botoes { display: flex; gap: 8px }
</style>
