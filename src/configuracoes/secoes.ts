// Seção nova nas configurações: uma tela nesta pasta, uma linha em `nomes.ts` e outra aqui.
import type { Component } from "vue";
import type { NomeIcone } from "../Icone.vue";
import { secoes as nomes } from "./nomes";
import Acervo from "./Acervo.vue";
import Agenda from "./Agenda.vue";
import Aparencia from "./Aparencia.vue";
import Atualizar from "./Atualizar.vue";
import Avisos from "./Avisos.vue";
import Bandeja from "./Bandeja.vue";
import Clima from "./Clima.vue";
import Captura from "./Captura.vue";
import Copiados from "./Copiados.vue";
import Dash from "./Dash.vue";
import Dock from "./Dock.vue";
import Encaixe from "./Encaixe.vue";
import Ilha from "./Ilha.vue";
import Iniciar from "./Iniciar.vue";
import Mural from "./Mural.vue";
import Palco from "./Palco.vue";
import Pulso from "./Pulso.vue";
import Som from "./Som.vue";
import Topo from "./Topo.vue";
import Widgets from "./Widgets.vue";
import Windows from "./Windows.vue";

const telas: Record<(typeof nomes)[number]["id"], Component> = {
  aparencia: Aparencia,
  mural: Mural,
  widgets: Widgets,
  ilha: Ilha,
  avisos: Avisos,
  topo: Topo,
  dock: Dock,
  iniciar: Iniciar,
  acervo: Acervo,
  captura: Captura,
  copiados: Copiados,
  encaixe: Encaixe,
  palco: Palco,
  pulso: Pulso,
  som: Som,
  bandeja: Bandeja,
  dash: Dash,
  clima: Clima,
  agenda: Agenda,
  windows: Windows,
  atualizar: Atualizar,
};
export const secoes: { id: string; nome: string; icone: NomeIcone; tela: Component }[] = nomes.map((s) => ({ ...s, tela: telas[s.id] }));
