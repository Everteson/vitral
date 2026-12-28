// Seção nova nas configurações: uma tela nesta pasta e uma linha aqui.
import type { Component } from "vue";
import type { NomeIcone } from "../Icone.vue";
import Acervo from "./Acervo.vue";
import Aparencia from "./Aparencia.vue";
import Avisos from "./Avisos.vue";
import Bandeja from "./Bandeja.vue";
import Clima from "./Clima.vue";
import Dash from "./Dash.vue";
import Dock from "./Dock.vue";
import Ilha from "./Ilha.vue";
import Iniciar from "./Iniciar.vue";
import Topo from "./Topo.vue";
import Windows from "./Windows.vue";

export const secoes: { id: string; nome: string; icone: NomeIcone; tela: Component }[] = [
  { id: "aparencia", nome: "Aparência", icone: "aparencia", tela: Aparencia },
  { id: "ilha", nome: "Ilha", icone: "ilha", tela: Ilha },
  { id: "avisos", nome: "Notificações", icone: "aviso", tela: Avisos },
  { id: "topo", nome: "Barra de cima", icone: "topo", tela: Topo },
  { id: "dock", nome: "Dock", icone: "dock", tela: Dock },
  { id: "iniciar", nome: "Iniciar", icone: "busca", tela: Iniciar },
  { id: "acervo", nome: "Acervo", icone: "pasta", tela: Acervo },
  { id: "bandeja", nome: "Bandeja", icone: "bandeja", tela: Bandeja },
  { id: "dash", nome: "Dashboard", icone: "painel", tela: Dash },
  { id: "clima", nome: "Clima", icone: "clima", tela: Clima },
  { id: "windows", nome: "Windows", icone: "janelas", tela: Windows },
];
