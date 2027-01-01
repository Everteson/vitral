<script setup lang="ts">
import { ref } from "vue";
import { esperar, usarPainel } from "../cartoes";
import { config } from "../config";
import Avisos from "./Avisos.vue";
import Calendario from "./Calendario.vue";
import { carregar, olhar, seguir } from "./notas";
import Relogio from "./Relogio.vue";
import Tempo from "./Tempo.vue";

/** Aberta pelo relógio da barra, fica encostada embaixo. */
const embaixo = location.hash.endsWith("-baixo");
/** Aberta pelo sino da barra de cima, são só as notificações. E com o sino ali, a agenda de cima não as repete. */
const soAvisos = location.hash === "#avisos", comAvisos = soAvisos || embaixo || !config.value.topo.ligada;
const raiz = ref<HTMLElement>();
usarPainel(raiz);
if (!soAvisos) { seguir(); void esperar(carregar()); olhar(); }
</script>

<template>
  <div ref="raiz" class="coluna" :class="{ embaixo }" @contextmenu.prevent><Avisos v-if="comAvisos" /><template v-if="!soAvisos"><Relogio /><Calendario :escrever="embaixo || !config.topo.ligada" /><Tempo /></template></div>
</template>
