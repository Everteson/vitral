// As partes das configurações, na ordem do menu. Sem as telas, para o Iniciar achar sem carregar todas.
import type { NomeIcone } from "../Icone.vue";
export const secoes = [
  { id: "aparencia", nome: "Aparência", icone: "aparencia" },
  { id: "mural", nome: "Mural", icone: "monitor" },
  { id: "widgets", nome: "Widgets", icone: "painel" },
  { id: "ilha", nome: "Ilha", icone: "ilha" },
  { id: "avisos", nome: "Notificações", icone: "aviso" },
  { id: "topo", nome: "Barra de cima", icone: "topo" },
  { id: "dock", nome: "Dock", icone: "dock" },
  { id: "iniciar", nome: "Iniciar", icone: "busca" },
  { id: "acervo", nome: "Acervo", icone: "pasta" },
  { id: "captura", nome: "Captura", icone: "captura" },
  { id: "copiados", nome: "Copiados", icone: "copiar" },
  { id: "encaixe", nome: "Encaixe", icone: "encaixe" },
  { id: "pulso", nome: "Pulso", icone: "pulso" },
  { id: "som", nome: "Som", icone: "volume" },
  { id: "bandeja", nome: "Bandeja", icone: "bandeja" },
  { id: "dash", nome: "Dashboard", icone: "painel" },
  { id: "clima", nome: "Clima", icone: "clima" },
  { id: "agenda", nome: "Agenda", icone: "agenda" },
  { id: "windows", nome: "Windows", icone: "janelas" },
  { id: "atualizar", nome: "Atualização", icone: "baixar" },
] as const satisfies { id: string; nome: string; icone: NomeIcone }[];
