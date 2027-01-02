<script lang="ts">
/** O que a pessoa escreveu e ainda não foi, por aviso. Fora do campo, porque ele pode ser desenhado de novo no meio. */
const rascunhos = new Map<number, { texto: string; erro: string }>();
</script>

<script setup lang="ts">
// Responder uma notificação escrevendo. Na ilha e na agenda.
import { ref, watch } from "vue";
import Icone from "./Icone.vue";
import { avisoLevar, avisoResponder, type Aviso } from "./ponte";
const props = defineProps<{ aviso: Aviso }>();
const emit = defineEmits<{ foco: [tem: boolean]; enviada: []; /** Não foi, e o motivo precisa de mais uma linha. */ falhou: [sim: boolean] }>();
const guardado = rascunhos.get(props.aviso.id);
const texto = ref(guardado?.texto ?? ""), erro = ref(guardado?.erro ?? ""), indo = ref(false), campo = ref<HTMLInputElement>();
watch([texto, erro], () => { if (texto.value) rascunhos.set(props.aviso.id, { texto: texto.value, erro: erro.value }); else rascunhos.delete(props.aviso.id); }, { flush: "sync" });
async function enviar() {
  const t = texto.value.trim();
  if (!t || indo.value) return;
  indo.value = true; erro.value = "";
  // Não foi: o que a pessoa escreveu continua ali.
  try { await avisoResponder(props.aviso.id, t); texto.value = ""; campo.value?.blur(); emit("enviada"); } catch (e) { erro.value = String(e); rascunhos.set(props.aviso.id, { texto: t, erro: erro.value }); }
  indo.value = false;
}
/** O que serve para qualquer app: a conversa abre com o texto pronto, e a pessoa só confere e envia. */
async function levar() {
  const t = texto.value.trim();
  if (!t || indo.value) return;
  indo.value = true;
  try { if (await avisoLevar(props.aviso.id, t)) { texto.value = ""; emit("enviada"); } else erro.value = "O texto ficou copiado: cole na conversa com Ctrl + V."; } catch (e) { erro.value = String(e); }
  indo.value = false;
}
watch(erro, (e) => emit("falhou", !!e), { immediate: true });
defineExpose({ escrito: () => !!texto.value.trim() });
</script>

<template>
  <form class="responder" @submit.prevent="enviar" @click.stop>
    <input ref="campo" v-model="texto" type="text" maxlength="2000" autocomplete="off" :placeholder="erro || aviso.campo || 'Responder'" :aria-label="`Responder ${aviso.titulo || aviso.app}`" :class="{ ruim: erro }" :title="erro" @focus="emit('foco', true)" @blur="emit('foco', false)" @keydown.esc.stop="campo?.blur()" />
    <button v-if="erro" type="button" class="levar" title="Abre a conversa no app com o seu texto já escrito. Você confere e envia." :disabled="!texto.trim() || indo" @click="levar">Abrir e colar</button>
    <button v-else type="submit" aria-label="Enviar" title="Enviar" :disabled="!texto.trim() || indo"><Icone nome="direita" :tamanho="16" /></button>
    <small v-if="erro" class="motivo" role="alert">{{ erro }}</small>
  </form>
</template>

<style>
.responder { display: flex; flex-wrap: wrap; gap: 6px; width: 100% }
.responder .motivo { width: 100%; padding: 0 4px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: var(--letra-2); line-height: 16px; color: var(--alerta) }
.responder input { flex: 1; min-width: 0; height: 32px; padding: 0 12px; border: 0; outline: 0; font: inherit; font-size: var(--letra); color: var(--texto); border-radius: var(--raio-campo); background: var(--campo); user-select: text }
.responder input:focus { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.responder input::placeholder { color: var(--texto-2) }
.responder input.ruim { box-shadow: inset 0 0 0 1.5px var(--alerta) }
.responder button { flex: none; width: 32px; height: 32px; border-radius: var(--raio-campo) }
.responder button.levar { width: auto; padding: 0 12px; font-size: var(--letra-2) }
</style>
