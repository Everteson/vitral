// Preferências, iguais às de `src-tauri/src/config.rs`. Mudou em uma janela, muda em todas.
import { ref } from "vue";
import { configLer, configMudar, ouvir } from "./ponte";
import { aplicarTema } from "./temas";

export interface Cidade { nome: string; regiao: string; lat: number; lon: number }
export interface App { id: string; nome: string }
export interface Link { nome: string; url: string }
/** Uma parte da tela. Cortada, vira duas: "v" lado a lado, "h" uma em cima da outra. */
export interface PedacoDeTela { corte: "" | "v" | "h"; em: number; partes: PedacoDeTela[] }
export interface Divisao { nome: string; parte: PedacoDeTela }
/** Os ajustes de um papel de parede. Porcentagens, e o matiz em graus. Encaixe vazio segue o "Encher a tela". */
export interface Ajuste { brilho: number; contraste: number; saturacao: number; matiz: number; encaixe: "" | "cobrir" | "ajustar" | "esticar" | "centralizar" | "livre"; inverter: boolean; zoom: number; x: number; y: number; velocidade: number; volume: number }
/** Um widget da área de trabalho. O canto dele é no espaço livre da tela, em pixels do CSS. */
export interface Widget { id: string; tipo: string; tela: number; x: number; y: number; tam: "p" | "m" | "g"; estilo: string; /** Os dos atalhos. Nulo mostra os do dashboard. */ apps: App[] | null }
export interface Config {
  tema: string;
  ilha: { retratil: boolean; avisarTroca: boolean; recados: boolean; silencio: boolean; volume: boolean; copias: boolean };
  topo: { ligada: boolean; fixa: boolean };
  /** Apps nulo é quem ainda não escolheu e vê os fixados da barra do Windows. */
  dock: { ligado: boolean; modo: "desviar" | "ocultar" | "fixo"; reservar: boolean; todas: boolean; previa: boolean; lado: "baixo" | "esquerda" | "direita"; alinhar: "inicio" | "centro" | "fim"; apps: App[] | null };
  icones: "originais" | "estilo" | "tema";
  lente: boolean;
  avisos: { agrupar: boolean; imagens: boolean };
  atualizar: { avisar: boolean; vista: string };
  widgets: { ligado: boolean; travados: boolean; lista: Widget[] };
  iniciar: { ligado: boolean; tecla: boolean; recentes: boolean; arquivos: boolean; fazer: boolean; moedas: boolean; apps: App[] | null };
  bandeja: { ligada: boolean; hora: boolean; escondidos: string[]; ordem: string[] };
  clima: { usarWindows: boolean; cidade: Cidade | null };
  /** As agendas de fora. Os endereços ficam cifrados, longe daqui. */
  agendas: { ligado: boolean; minutos: number };
  palco: { ligado: boolean; abrir: boolean; fechar: boolean; botao: boolean; vibrar: boolean; fps: boolean; tela: number; apps: App[] | null; escondidos: string[]; usos: Record<string, number> };
  windows: { cedo: boolean; barra: boolean; atalhos: boolean; altTab: boolean; altTabJeito: "rolo" | "grade"; /** Minimizar e voltar escorrendo até o dock. */ liquido: boolean; menuArea: boolean; barraTarefas: "mostrar" | "ocultar" | "esconder"; /** Dock, ilha e barra de cima com um app em tela cheia. */ telaCheia: "sumir" | "mouse" };
  /** Nulo é quem ainda não escolheu e vê as sugestões. */
  dash: { nome: string; apps: App[] | null; links: Link[] | null };
  /** O mixer. Protegidos usam o nome do programa como id. */
  som: { icone: boolean; atalhos: boolean; escondidos: string[]; modos: { id: string; nome: string; volume: number | null; apps: { chave: string; nome: string; volume: number; mudo: boolean }[] }[]; protegidos: App[]; abaixar: { ligado: boolean; nivel: number; oque: "musica" | "navegador" | "tudo" }; regras: { ligado: boolean; voltar: boolean; lista: { app: string; nome: string; modo: string }[] } };
  encaixe: { ligado: boolean; arrastar: boolean; tecla: boolean; /** Parar o mouse no botão de maximizar. */ maximizar: boolean; lembrar: boolean; vao: number; divisoes: Divisao[]; /** Qual divisão cada tela usa, a principal primeiro. */ telas: number[] };
  /** A lista dos arquivos do PC inteiro. */
  indice: { ligado: boolean };
  /** O gerenciador de tarefas. Passo em segundos. */
  pulso: { tecla: boolean; historico: boolean; dias: number; passo: number; colunas: string[]; sensores: boolean };
  /** Papel de parede em vídeo. Um arquivo por tela, a principal primeiro. */
  /** A tela de descanso, antes da senha do Windows. */
  descanso: { ligado: boolean; minutos: number; senha: boolean; arquivo: string; clima: boolean; proximo: boolean; musica: boolean };
  mural: { ligado: boolean; telas: string[]; pastas: string[]; pausar: string; quadros: number; encher: boolean; som: boolean; volume: number; internet: boolean; ajustes: Record<string, Ajuste> };
  captura: { ligada: boolean; tecla: boolean; print: boolean; salvar: boolean; editar: boolean; /** Win + Shift + R. */ gravar: boolean; som: boolean; mic: boolean; quadros: number };
  /** O histórico do que foi copiado. Dias 0 é sem prazo. */
  copiados: { ligado: boolean; tecla: boolean; imagens: boolean; dias: number; ignorar: App[] };
  /** Fixados nulo é quem ainda não escolheu e vê as pastas de sempre. */
  acervo: { noLugar: boolean; tomar: boolean; saltar: boolean; ocultos: boolean; finais: boolean; vista: "lista" | "grade"; painel: boolean; tamanhos: boolean };
}
export type Parte = { [K in keyof Config]?: Config[K] extends object ? Partial<Config[K]> : Config[K] };

export const padrao: Config = { som: { icone: true, atalhos: false, escondidos: [], modos: [], protegidos: [], abaixar: { ligado: false, nivel: 0.3, oque: "musica" }, regras: { ligado: false, voltar: true, lista: [] } }, encaixe: { ligado: false, arrastar: true, tecla: true, maximizar: true, lembrar: false, vao: 8, divisoes: [], telas: [] }, indice: { ligado: false }, pulso: { tecla: false, historico: false, dias: 30, passo: 1, colunas: [], sensores: false }, palco: { ligado: false, abrir: true, fechar: true, botao: true, vibrar: true, fps: false, tela: 0, apps: null, escondidos: [], usos: {} }, descanso: { ligado: false, minutos: 10, senha: true, arquivo: "", clima: true, proximo: true, musica: true }, mural: { ligado: false, telas: [], pastas: [], pausar: "janela", quadros: 30, encher: true, som: false, volume: 0.3, internet: false, ajustes: {} }, captura: { ligada: false, tecla: true, print: true, salvar: true, editar: false, gravar: true, som: true, mic: false, quadros: 30 }, copiados: { ligado: false, tecla: true, imagens: true, dias: 30, ignorar: [] }, acervo: { noLugar: false, tomar: true, saltar: true, ocultos: false, finais: true, vista: "lista", painel: false, tamanhos: false }, tema: "vidro", icones: "estilo", lente: false, ilha: { retratil: true, avisarTroca: true, recados: true, silencio: false, volume: true, copias: true }, topo: { ligada: true, fixa: false }, dock: { ligado: true, modo: "desviar", reservar: false, todas: true, previa: true, lado: "baixo", alinhar: "centro", apps: null }, bandeja: { ligada: true, hora: true, escondidos: [], ordem: [] }, avisos: { agrupar: true, imagens: true }, atualizar: { avisar: true, vista: "" }, widgets: { ligado: true, travados: false, lista: [] }, iniciar: { ligado: true, tecla: true, recentes: true, arquivos: true, fazer: true, moedas: true, apps: null }, clima: { usarWindows: true, cidade: null }, agendas: { ligado: true, minutos: 15 }, windows: { cedo: true, barra: true, atalhos: false, altTab: true, altTabJeito: "rolo", liquido: true, menuArea: true, telaCheia: "sumir", barraTarefas: "mostrar" }, dash: { nome: "", apps: null, links: null } };
export const config = ref<Config>(padrao);

async function receber(c: Config) { config.value = c; await aplicarTema(c.tema); }
export async function iniciarConfig() {
  ouvir("config", receber);
  await receber(await configLer().catch(() => padrao));
}
export const mudar = (parte: Parte) => configMudar(parte);
