// Preferências, iguais às de `src-tauri/src/config.rs`. Mudou em uma janela, muda em todas.
import { ref } from "vue";
import { configLer, configMudar, ouvir } from "./ponte";
import { aplicarTema } from "./temas";

export interface Cidade { nome: string; regiao: string; lat: number; lon: number }
export interface App { id: string; nome: string }
export interface Link { nome: string; url: string }
export interface Config {
  tema: string;
  ilha: { retratil: boolean; avisarTroca: boolean; recados: boolean; silencio: boolean };
  topo: { ligada: boolean; fixa: boolean };
  /** Apps nulo é quem ainda não escolheu e vê os fixados da barra do Windows. */
  dock: { ligado: boolean; modo: "desviar" | "ocultar" | "fixo"; reservar: boolean; lado: "baixo" | "esquerda" | "direita"; alinhar: "inicio" | "centro" | "fim"; apps: App[] | null };
  icones: "originais" | "tema";
  avisos: { agrupar: boolean };
  iniciar: { ligado: boolean; tecla: boolean; recentes: boolean; arquivos: boolean; apps: App[] | null };
  bandeja: { ligada: boolean; hora: boolean; escondidos: string[]; ordem: string[] };
  clima: { usarWindows: boolean; cidade: Cidade | null };
  windows: { barra: boolean; atalhos: boolean; altTab: boolean; barraTarefas: "mostrar" | "ocultar" | "esconder" };
  /** Nulo é quem ainda não escolheu e vê as sugestões. */
  dash: { nome: string; apps: App[] | null; links: Link[] | null };
}
export type Parte = { [K in keyof Config]?: Config[K] extends object ? Partial<Config[K]> : Config[K] };

export const padrao: Config = { tema: "vidro", icones: "originais", ilha: { retratil: true, avisarTroca: true, recados: true, silencio: false }, topo: { ligada: true, fixa: false }, dock: { ligado: true, modo: "desviar", reservar: false, lado: "baixo", alinhar: "centro", apps: null }, bandeja: { ligada: true, hora: true, escondidos: [], ordem: [] }, avisos: { agrupar: true }, iniciar: { ligado: true, tecla: true, recentes: true, arquivos: true, apps: null }, clima: { usarWindows: true, cidade: null }, windows: { barra: true, atalhos: false, altTab: true, barraTarefas: "mostrar" }, dash: { nome: "", apps: null, links: null } };
export const config = ref<Config>(padrao);

async function receber(c: Config) { config.value = c; await aplicarTema(c.tema); }
export async function iniciarConfig() {
  ouvir("config", receber);
  await receber(await configLer().catch(() => padrao));
}
export const mudar = (parte: Parte) => configMudar(parte);
