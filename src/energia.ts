// O que o botão de energia oferece. Desligar pede dois cliques: um abre a lista, outro escolhe.
import type { NomeIcone } from "./Icone.vue";
export type Acao = "bloquear" | "suspender" | "reiniciar" | "desligar";
export const opcoesEnergia: { nome: string; icone: NomeIcone; acao: Acao }[] = [
  { nome: "Suspender", icone: "lua", acao: "suspender" },
  { nome: "Reiniciar", icone: "reiniciar", acao: "reiniciar" },
  { nome: "Desligar", icone: "sair", acao: "desligar" },
];
