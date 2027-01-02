// Conversa com o Rust. Fora do app (navegador, durante o desenho da tela) usa dados de exemplo.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { Evento } from "./agenda/itens";
import type { NomeIcone } from "./Icone.vue";
import type { Ajuste, App, Config, Parte } from "./config";
import type { Copiado } from "./copiados/lista";

export interface Musica {
  titulo: string; artista: string; app: string; tocando: boolean;
  posicao: number; duracao: number; podeVoltar: boolean; podeAvancar: boolean; podeMover: boolean;
}
export interface Cartao { x: number; y: number; w: number; h: number; r: number }
export interface Aviso { id: number; app: string; appId: string; icone: string | null; titulo: string; texto: string; quando: number; /** Os botões dele. */ /** A imagem pequena da captura. */ foto?: string | null; /** A foto de quem mandou, e se ela é um círculo. */ rosto?: string | null; redondo?: boolean; /** A figura grande que veio junto. */ figura?: string | null; acoes: string[]; /** Dá para responder escrevendo; o texto é a sugestão do app. */ campo?: string | null; /** Ligação e despertador: fica até a pessoa responder. */ espera: boolean; importante: boolean }
export interface Nota { id: number; dia: string; hora: string; texto: string }
export interface Local { lat: number; lon: number; cidade: string | null }
export interface Som { volume: number; mudo: boolean; saidas: { id: string; nome: string; tipo: string; atual: boolean }[] }
export interface Monitor { id: number; brilho: number }
export interface Perfil { nome: string; foto: string | null; ligadoMs: number }
export interface Medida { nome: string; uso: number; graus?: number | null }
export interface Microfone { nome: string; mudo: boolean; emUso: boolean }
/** O que o PC não tem vem nulo. */
export interface EstadoTopo { rede: { tipo: "cabo" | "wifi" | "nenhuma"; nome: string }; bluetooth: boolean | null; bateria: { nivel: number; carregando: boolean } | null; volume: number | null; mudo: boolean; avisos: number }
export interface Botoes { luzNoturna: boolean | null; legendas: boolean }
export interface ItemDock { id: string; nome: string; fixo: boolean; janelas: { h: number; titulo: string; ativa: boolean }[] }
/** `app` é o nome do programa, sem .exe. */
export interface IconeBandeja { id: string; app: string; dica: string; imagem: string | null; /** Só nos nossos. */ icone?: NomeIcone }
export interface Recente { id: string; nome: string; sobre: string }
/** `proporcao` é a largura dividida pela altura. */
export interface Opcao { h: number; titulo: string; app: string; nome: string; minimizada: boolean; proporcao: number }
export interface TemaDaPasta { id: string; ficha: string; css: string; erro: string | null }
/** `frequente` é a que o Windows pôs sozinho, de tanto ser usada. `solto` é pendrive. */
export interface Lugar { caminho: string; nome: string; tipo: "fixa" | "frequente" | "nuvem" | "disco" | "solto" | "cd" | "rede"; total: number; livre: number }
/** `abas` só vem quando a janela está voltando de uma queda. */
export interface Comeco { caminho: string; marcar: string | null; /** Quando são vários. */ marcados: string[]; abas: string[]; atual: number; aviso: string; /** Já abre procurando isto. */ busca: string }
export interface Ramo { caminho: string; nome: string; /** Tem pasta dentro. */ abre: boolean }
export interface RecenteDoWindows { caminho: string; nome: string; quando: number }
export interface Obra { id: number; acao: string; nome: string; feitos: number; quantos: number; bytes: number; total: number; parada: boolean; ms: number }
interface LadoDaPergunta { tam: number; data: number }
export interface PerguntaDaObra { id: number; acao: string; quantos: number; nome: string; pasta: string; novo: LadoDaPergunta; antigo: LadoDaPergunta }
export interface FimDaObra { id: number; acao: string; feitos: number; pulados: number; quantasFalhas: number; falhas: { caminho: string; motivo: string }[]; negado: boolean; semLixeira: boolean; cancelada: boolean; destino: string; novos: string[]; desfaz: boolean }
export interface Arrasto { fase: "entra" | "passa" | "sai" | "solta"; x: number; y: number; quantos: number; acao: "" | "mover" | "copiar" | "atalho"; direito: boolean }
type Eventos = { "avisos-mudou": number; /** Uma janela acabou de escorrer para o ícone dela. */ "dock-bate": number; palco: EstadoDoPalco; contador: Medidas; "palco-botao": string; icone_mudou: string; vidro: null; "pulso-alvo": null; "tauri://drag-drop": { paths: string[] }; medidor: Medidor; encaixe: { areas: [number, number, number, number][]; atual: number }; captura: boolean; "captura-modo": ModoDaCaptura; editar: null; "copiados-mudou": null; copiados: [abrir: boolean, direita: boolean]; arrasto: Arrasto; obras: Obra[]; "obras-ilha": Obra[]; atualizar: EstadoAtualizar; camaleao: Paleta; notas: Nota[]; eventos: Evento[]; agendas: AgendaDeFora[]; "widgets-vistos": boolean; area: MenuDaArea | null; "config-secao": null; "obra-ilha-fim": { acao: string; feitos: number; falhas: number }; "obra-pergunta": PerguntaDaObra; "obra-fim": FimDaObra; prancheta: string[]; lugares: null; "menu-pediu": string; disco: string | null; "pasta-mudou": string; "recado-saiu": number[]; marcar: [pasta: string, nomes: string[]]; maximizada: boolean; temas: null; "dock-itens": ItemDock[]; "dock-visivel": [dock: boolean, canto: boolean]; bandeja: IconeBandeja[]; iniciar: boolean; alternar: [lista: Opcao[], atual: number, vez: number, rolo: boolean]; "alternar-atual": number; "alternar-seta": [dx: number, dy: number]; recado: Aviso; musica: Musica; capa: string | null; onda: number[]; perto: boolean; config: Config };

export const noApp = "__TAURI_INTERNALS__" in window;
const exemplo: Musica = { titulo: "Música de exemplo", artista: "Artista", app: "", tocando: true, posicao: 60000, duracao: 200000, podeVoltar: true, podeAvancar: true, podeMover: true };
const mandar = (comando: string, dados?: Record<string, unknown>) => (noApp ? invoke<void>(comando, dados) : Promise.resolve());

export const agora = () => (noApp ? invoke<[Musica, string | null]>("agora") : Promise.resolve([exemplo, null] as [Musica, string | null]));
export const tocar = (acao: "alternar" | "voltar" | "avancar" | "mover", posicao?: number) => mandar("tocar", { acao, posicao });
export const ondaLigar = (ligada: boolean) => mandar("onda_ligar", { ligada });
export const moverVidro = (cartoes: Cartao[], forca: number, ms: number, comVidro: boolean) => mandar("vidro", { cartoes, forca, ms, comVidro });
export const configLer = () => (noApp ? invoke<Config>("config_ler") : Promise.reject());
export const configMudar = (parte: Parte) => mandar("config_mudar", { parte });
export const localWindows = () => (noApp ? invoke<Local>("local_windows") : Promise.reject("Sem Windows no navegador."));
let provisorias: Nota[] = [];
export const localNome = (lat: number, lon: number) => (noApp ? invoke<string | null>("local_nome", { lat, lon }) : Promise.resolve(null));
export const notasLer = () => (noApp ? invoke<Nota[]>("notas_ler") : Promise.resolve(provisorias));
export const notaCriar = (dia: string, hora: string, texto: string) => (noApp ? invoke<Nota[]>("nota_criar", { dia, hora, texto }) : Promise.resolve((provisorias = [...provisorias, { id: Date.now(), dia, hora, texto }])));
export const notaApagar = (id: number) => (noApp ? invoke<Nota[]>("nota_apagar", { id }) : Promise.resolve((provisorias = provisorias.filter((n) => n.id !== id))));
/** O endereço dela não volta para a tela. */
export interface AgendaDeFora { id: number; nome: string; cor: number; ligada: boolean; quantos: number; quando: number; erro: string }
export const agendasLer = () => (noApp ? invoke<AgendaDeFora[]>("agendas_ler") : Promise.resolve([]));
export const agendasEventos = () => (noApp ? invoke<Evento[]>("agendas_eventos") : Promise.resolve([]));
export const agendasPor = (endereco: string) => mandar("agendas_por", { endereco });
export const agendasMudar = (id: number, m: { ligada?: boolean; cor?: number; nome?: string }) => mandar("agendas_mudar", { id, ...m });
export const agendasTirar = (id: number) => mandar("agendas_tirar", { id });
export const agendasOlhar = (ja: boolean) => mandar("agendas_olhar", { ja });
export const agendasSite = () => mandar("agendas_site");
export const avisosLer = () => (noApp ? invoke<Aviso[]>("avisos_ler") : Promise.resolve([]));
export const avisoFechar = (id: number) => mandar("aviso_fechar", { id });
export const avisosLimpar = () => mandar("avisos_limpar");
/** Clicar no aviso, ou num botão dele, faz o que faria no Windows. */
export const avisoResponder = (id: number, texto: string) => mandar("aviso_responder", { id, texto });
/** Abre a conversa com o texto já colado, sem enviar. Falso se só deu para copiar. */
export const avisoLevar = (id: number, texto: string) => (noApp ? invoke<boolean>("aviso_levar", { id, texto }) : Promise.resolve(true));
export const ilhaEscrever = (sim: boolean) => mandar("ilha_escrever", { sim });
export const avisoAbrir = (id: number, qual?: number) => mandar("aviso_abrir", { id, qual });
export const somLer = () => (noApp ? invoke<Som>("som_ler") : Promise.resolve<Som>({ volume: 0.6, mudo: false, saidas: [{ id: "a", nome: "Alto-falantes (Exemplo)", tipo: "volume", atual: true }] }));
export const somMudar = (m: { volume?: number; mudo?: boolean; saida?: string }) => mandar("som_mudar", m);
export const brilhoLer = () => (noApp ? invoke<Monitor[]>("brilho_ler") : Promise.resolve([{ id: 0, brilho: 0.8 }]));
export const brilhoMudar = (id: number, brilho: number) => mandar("brilho_mudar", { id, brilho });
export const botoesLer = () => (noApp ? invoke<Botoes>("botoes_ler") : Promise.resolve({ luzNoturna: false, legendas: false }));
export const luzMudar = (ligar: boolean) => mandar("luz_mudar", { ligar });
export const legendasMudar = (ligar: boolean) => mandar("legendas_mudar", { ligar });
export const paginaAbrir = (qual: "transmitir" | "proximidade" | "acessibilidade" | "energia" | "som" | "luz" | "configuracoes" | "bluetooth" | "rede" | "hora") => mandar("pagina_abrir", { qual });
export const configAbrir = () => mandar("config_abrir");
export const sair = () => mandar("sair");
export const painelAlternar = (qual: "agenda" | "rapido" | "dash" | "avisos" | "notas" | "mixer" | "energia", embaixo = false) => mandar("painel_alternar", { qual, embaixo });
export const perfilLer = () => (noApp ? invoke<Perfil>("perfil_ler") : Promise.resolve({ nome: "Pessoa", foto: null, ligadoMs: 18000000 }));
/** `placa`: com a de vídeo também. */
export const sistemaLer = (placa = false) => (noApp ? invoke<Medida[]>("sistema_ler", { placa }) : Promise.resolve([{ nome: "CPU", uso: 0.24 }, { nome: "RAM", uso: 0.43 }]));
export const appsListar = () => (noApp ? invoke<App[]>("apps_listar") : Promise.resolve([]));
export const appsSugerir = () => (noApp ? invoke<App[]>("apps_sugerir") : Promise.resolve([]));
export const iconeTrocar = (id: string) => mandar("icone_trocar", { id });
export const iconeVoltar = (id: string) => mandar("icone_voltar", { id });
export const bandejaMenu = (qual: string) => mandar("bandeja_menu", { qual });
export const appIcone = (id: string) => (noApp ? invoke<string | null>("app_icone", { id }) : Promise.resolve(null));
/** Uma linha do menu da área de trabalho. O ícone é um nosso, ou o endereço de um de fora. */
export interface LinhaDaArea { id: number; nome: string; tecla: string; sub: LinhaDaArea[]; marca: "" | "certo" | "ponto"; apagada: boolean; separa: boolean; icone: string }
export interface MenuDaArea { linhas: LinhaDaArea[]; x: number; y: number; direita: boolean; ao_lado: boolean }
/** As cores que o papel de parede dá, em `#rrggbb`. */
export type Paleta = Record<"destaque" | "no_destaque" | "segunda" | "texto" | "texto2" | "alta" | "baixa" | "icone_escuro" | "icone_claro", string>;
export const camaleaoLer = () => (noApp ? invoke<Paleta>("camaleao_ler") : Promise.resolve(null));
export interface EstadoAtualizar { aqui: string; nova: { versao: string; notas: string } | null; fazendo: "" | "olhando" | "baixando"; erro: string; olhou: boolean; instalado: boolean }
export const atualizarLer = () => (noApp ? invoke<EstadoAtualizar>("atualizar_ler") : Promise.resolve(null));
export const atualizarOlhar = () => mandar("atualizar_olhar");
export const atualizarInstalar = () => mandar("atualizar_instalar");
/** O espaço livre de cada tela, a principal primeiro. */
export const widgetsTelas = () => (noApp ? invoke<{ largura: number; altura: number }[]>("widgets_telas") : Promise.resolve([{ largura: innerWidth, altura: innerHeight }]));
export const widgetsVistos = () => (noApp ? invoke<boolean>("widgets_vistos") : Promise.resolve(true));
/** Em que tela o mouse está, e onde nela. */
export const widgetsMouse = () => (noApp ? invoke<[number, number, number] | null>("widgets_mouse") : Promise.resolve(null));
export const areaPronta = () => mandar("area_pronta");
export const areaEscolher = (id: number) => mandar("area_escolher", { id });
export const configAbrirEm = (secao: string) => mandar("config_abrir_em", { secao });
export const configSecao = () => (noApp ? invoke<string | null>("config_secao") : Promise.resolve(null));
/** Os tempos são em segundos, e zero é nunca. O que falta vem em milésimos. */
export interface EstadoDaEnergia { bateria: { nivel: number; carregando: boolean; faltam: number | null } | null; modo: "" | "economia" | "equilibrado" | "desempenho"; planos: { id: string; nome: string; atual: boolean }[]; tela: number | null; sono: number | null; acordado: boolean; acordadoFalta: number | null; agendado: string | null; agendadoFalta: number | null; cpu: number | null; placa: number | null }
export const planoLer = () => (noApp ? invoke<EstadoDaEnergia>("plano_ler") : Promise.resolve<EstadoDaEnergia>({ bateria: { nivel: 72, carregando: false, faltam: 9000 }, modo: "equilibrado", planos: [{ id: "a", nome: "Equilibrado", atual: true }, { id: "b", nome: "Alto desempenho", atual: false }], tela: 600, sono: 1800, acordado: false, acordadoFalta: null, agendado: null, agendadoFalta: null, cpu: 41, placa: 28 }));
export const planoMudar = (qual: string, valor: string) => mandar("plano_mudar", { qual, valor });
export const dashAbrir = (tipo: "app" | "link" | "acao" | "energia", alvo: string) => mandar("dash_abrir", { tipo, alvo });
export const topoLer = (tudo = true) => (noApp ? invoke<EstadoTopo>("topo_ler", { tudo }) : Promise.resolve<EstadoTopo>({ rede: { tipo: "wifi", nome: "Exemplo" }, bluetooth: true, bateria: { nivel: 80, carregando: false }, volume: 0.6, mudo: false, avisos: 2 }));
export const micLer = () => (noApp ? invoke<Microfone | null>("mic_ler") : Promise.resolve({ nome: "Microfone", mudo: false, emUso: false }));
export const micMudar = (mudo: boolean) => mandar("mic_mudar", { mudo });
export const energiaMudar = (acao: "bloquear" | "suspender" | "reiniciar" | "desligar") => mandar("energia", { acao });
const dockExemplo: ItemDock[] = ["Navegador", "Terminal", "Música"].map((nome, i) => ({ id: nome, nome, fixo: i < 2, janelas: i ? [{ h: i, titulo: `${nome} aberto`, ativa: i === 1 }] : [] }));
export const dockLer = () => (noApp ? invoke<[ItemDock[], boolean, boolean]>("dock_ler") : Promise.resolve<[ItemDock[], boolean, boolean]>([dockExemplo, true, true]));
export const dockFixados = () => (noApp ? invoke<App[]>("dock_fixados") : Promise.resolve([]));
export interface LinhaDoApp { nome: string; sobre: string; icone: string; tarefa: boolean }
/** Os recentes e as tarefas do app, os mesmos da barra do Windows. A tela só devolve a posição do escolhido. */
export const dockLista = (id: string) => (noApp ? invoke<LinhaDoApp[]>("dock_lista", { id }) : Promise.resolve([]));
export const dockDaLista = (id: string, qual: number) => mandar("dock_da_lista", { id, qual });
export const dockAgir = (acao: "abrir" | "alternar" | "focar" | "fechar" | "iniciar" | "busca", id: string, janela = 0) => mandar("dock_agir", { acao, id, janela });
export const dockSoltar = (caminhos: string[]) => (noApp ? invoke<App[]>("dock_soltar", { caminhos }) : Promise.resolve([]));
/** Arquivo ou atalho arrastado de fora, em cima desta janela. Medidas em pixels do CSS. */
export function ouvirArrasto(fn: (e: { tipo: DragDropEvent["type"]; x: number; y: number; caminhos: string[] }) => void) {
  if (noApp) void getCurrentWebview().onDragDropEvent(({ payload: p }) => fn({ tipo: p.type, x: "position" in p ? p.position.x / devicePixelRatio : 0, y: "position" in p ? p.position.y / devicePixelRatio : 0, caminhos: "paths" in p ? p.paths : [] }));
}
export const bandejaLer = () => (noApp ? invoke<IconeBandeja[]>("bandeja_ler") : Promise.resolve([]));
export const bandejaClicar = (id: string, botao: "esquerdo" | "direito" | "meio" | "duplo") => mandar("bandeja_clicar", { id, botao });
type Area = [x: number, y: number, w: number, h: number];
/** Onde cada um fica quando está à vista, para o Rust saber se uma janela ou o mouse passou por ali. */
export const dockLugares = (dock: Area | null, canto: Area | null) => mandar("dock_lugares", { dock, canto });
export const iniciarLer = () => (noApp ? invoke<[App[], Recente[]]>("iniciar_ler") : Promise.resolve<[App[], Recente[]]>([[], []]));
export const iniciarApps = (refazer: boolean) => (noApp ? invoke<App[]>("iniciar_apps", { refazer }) : Promise.resolve([]));
export const iniciarArquivos = (texto: string) => (noApp ? invoke<Recente[]>("iniciar_arquivos", { texto }) : Promise.resolve([]));
export const iniciarAgir = (acao: "abrir" | "admin" | "local" | "pagina" | "arquivos" | "web", alvo: string) => (noApp ? invoke<void>("iniciar_agir", { acao, alvo }) : Promise.resolve());
export const iniciarPronto = () => mandar("iniciar_pronto");
export interface NoEditor { id: number; largura: number; altura: number; arquivo: string | null; para: string | null }
export type ModoDaCaptura = "imagem" | "video" | "texto";
export interface Gravacao { fase: "pronta" | "contando" | "gravando" | "salvando"; tempo: number; faltam: number; pausada: boolean; som: boolean; mic: boolean; semMic: boolean; largura: number; altura: number }
export const gravacaoLer = () => (noApp ? invoke<Gravacao | null>("gravacao_ler") : Promise.resolve<Gravacao | null>({ fase: "gravando", tempo: 83000, faltam: 3, pausada: false, som: true, mic: false, semMic: false, largura: 1280, altura: 720 }));
export const gravacaoAgir = (acao: "iniciar" | "parar" | "pausar" | "som" | "mic" | "descartar") => mandar("gravacao_agir", { acao });
export const capturaPronta = () => (noApp ? invoke<boolean>("captura_pronta") : Promise.resolve(false));
export const capturaComeco = () => invoke<{ largura: number; altura: number; janelas: number[][]; mouse: [number, number] | null; modo: ModoDaCaptura } | null>("captura_comeco");
export const capturaTela = () => invoke<ArrayBuffer>("captura_tela");
export const capturaFim = (area: [number, number, number, number], modo: ModoDaCaptura) => invoke<void>("captura_fim", { area, modo });
export const capturaCor = (cor: string) => mandar("captura_cor", { cor });
export const capturaModo = (modo: ModoDaCaptura) => mandar("captura_modo", { modo });
export const capturaSair = () => mandar("captura_sair");
export const editorLer = () => invoke<NoEditor>("editor_ler");
export const editorImagem = (id: number) => invoke<ArrayBuffer>("editor_imagem", { id });
/** Manda a imagem pronta e o que fazer com ela. Devolve o que dizer para a pessoa. */
export const editorUsar = (id: number, acao: "copiar" | "salvar" | "acervo" | "letras", png: Uint8Array) => invoke<string>("editor_usar", png, { headers: { id: String(id), acao } });
type Quadro = [x: number, y: number, l: number, a: number];
export interface EscolhaDeEncaixe { /** Vazio quando não tem janela na frente. */ janela: string; app: string; divisoes: [nome: string, partes: Quadro[]][]; /** A desta tela. */ atual: number; proporcao: number; /** Quantas janelas a arrumação guardada tem. */ guardada: number }
export const encaixeEscolha = () => (noApp ? invoke<EscolhaDeEncaixe>("encaixe_escolha") : Promise.resolve<EscolhaDeEncaixe>({ janela: "Exemplo", app: "", divisoes: [["Metades", [[0, 0, 0.5, 1], [0.5, 0, 0.5, 1]]]], atual: 0, proporcao: 1.7, guardada: 0 }));
export const encaixeUsar = (divisao: number, parte: number | null) => mandar("encaixe_usar", { divisao, parte });
export const encaixeGuardar = () => (noApp ? invoke<number>("encaixe_guardar") : Promise.resolve(0));
export const encaixeVoltar = () => (noApp ? invoke<number>("encaixe_voltar") : Promise.resolve(0));
export interface LinhaDoSom { chave: string; app: string; nome: string; volume: number; mudo: boolean; nivel: number; mandado: string | null }
export interface SaidaDoSom { id: string; nome: string; tipo: string; atual: boolean; volume: number; mudo: boolean; nivel: number; apps: LinhaDoSom[] }
export interface EstadoDoMixer { saidas: SaidaDoSom[]; mic: { nome: string; volume: number; mudo: boolean; nivel: number } | null }
type Mexer = { volume?: number; mudo?: boolean };
export type OrdemDoMixer = ({ tipo: "app"; chave: string; saida?: string } & Mexer) | ({ tipo: "saida"; id: string } & Mexer) | { tipo: "usar"; id: string } | { tipo: "mandar"; chave: string; saida: string | null } | ({ tipo: "microfone" } & Mexer) | { tipo: "modo"; id: string } | { tipo: "guardar"; nome: string };
export const mixerLer = () => soNoApp<EstadoDoMixer>("mixer_ler");
export const mixerMudar = (ordem: OrdemDoMixer) => mandar("mixer_mudar", { ordem });
export const mixerOcupadas = () => soNoApp<boolean>("mixer_ocupadas");
export interface Medidor { icone: string; nome: string; valor: number | null; texto: string }
export interface EstadoDoIndice { ligado: boolean; /** Disco e quantos itens tem. */ prontos: [string, number][]; lendo: string; lidos: number; /** A leitura com permissão de administrador. */ rapida: { andando: boolean; disco: string; lidos: number; recado: string } }
export const indiceRapido = () => mandar("indice_rapido");
export const indiceEstado = () => (noApp ? invoke<EstadoDoIndice>("indice_estado") : Promise.resolve<EstadoDoIndice>({ ligado: false, prontos: [], lendo: "", lidos: 0, rapida: { andando: false, disco: "", lidos: 0, recado: "" } }));
export const copiadosLer = () => (noApp ? invoke<{ itens: Copiado[] }>("copiados_ler") : Promise.resolve({ itens: [] as Copiado[] }));
export const copiadosPronto = () => mandar("copiados_pronto");
/** Some, volta para onde a pessoa estava e cola. Sem `colar`, só fica pronto para o Ctrl + V. */
export const copiadosUsar = (id: number, simples: boolean, colar: boolean) => invoke<void>("copiados_usar", { id, simples, colar });
export const copiadosImagem = (id: number, inteira: boolean) => invoke<ArrayBuffer>("copiados_imagem", { id, inteira });
export const copiadosTexto = (id: number) => invoke<string>("copiados_texto", { id });
export const copiadosFixar = (id: number, sim: boolean) => mandar("copiados_fixar", { id, sim });
export const copiadosApagar = (id: number) => mandar("copiados_apagar", { id });
export const copiadosLimpar = () => mandar("copiados_limpar");
export const copiadosLevar = (id: number) => invoke<void>("copiados_levar", { id });
export const iniciarAlternar = () => mandar("iniciar_alternar");
export const partidaLer = () => (noApp ? invoke<boolean>("partida_ler") : Promise.resolve(false));
export const partidaMudar = (ligar: boolean) => mandar("partida_mudar", { ligar });
export const partidaCedo = (sim: boolean) => mandar("partida_cedo", { sim });
/** A borda curva do vidro. Recusa se este Windows não aceita. */
export const lenteMudar = (sim: boolean) => mandar("lente_mudar", { sim });
export const alternarMiniaturas = (vez: number, lugares: { h: number; x: number; y: number; w: number; a: number }[]) => mandar("alternar_miniaturas", { vez, lugares });
export const alternarIr = (i: number) => mandar("alternar_ir", { i });
export const alternarEscolher = (i: number) => mandar("alternar_escolher", { i });
/** Clique no rolo, em pixels da tela. Quem sabe o que está ali é o Rust, que desenha ele. */
export const alternarTocar = (x: number, y: number) => mandar("alternar_tocar", { x, y });
export const alternarArrumada = (vez: number) => mandar("alternar_arrumada", { vez });
/** Onde cada ícone do dock fica quando ele está à vista, e de que janelas ele é. */
export const dockIcones = (icones: [number[], [number, number, number, number]][]) => mandar("dock_icones", { icones });
export const roloCara = (cara: { ligado: number[]; verso: number[]; raio: number; degraus: number }) => mandar("rolo_cara", { cara });
/** Largura dividida pela altura de cada janela, para a prévia. */
export const dockPrevia = (janelas: number[]) => (noApp ? invoke<number[]>("dock_previa", { janelas }) : Promise.resolve(janelas.map(() => 1.6)));
/** `anda` é o caminho do balão, quando ele vai de um app para o outro: as imagens vão junto. */
export const dockMiniaturas = (lugares: { h: number; x: number; y: number; w: number; a: number }[], anda: { de: number[]; ate: number[]; dura: number; degraus: number } | null = null) => mandar("dock_miniaturas", { lugares, anda });
export const dockSegurar = (sim: boolean) => mandar("dock_segurar", { sim });
export const temasLer = () => (noApp ? invoke<TemaDaPasta[]>("temas_ler") : Promise.resolve([]));
export const temaCriar = (nome: string, base: string, ficha: object) => (noApp ? invoke<string>("tema_criar", { nome, base, ficha }) : Promise.reject("Só no app."));
/** Vazio abre a pasta que tem todos. */
export const temasPasta = (id: string) => mandar("temas_pasta", { id });
const soNoApp = <T>(comando: string, dados?: Record<string, unknown>) => (noApp ? invoke<T>(comando, dados) : Promise.reject<T>("Só no app."));
export const acervoAbrir = (caminho = "") => mandar("acervo_abrir", { caminho });
export const acervoComeco = () => soNoApp<Comeco>("acervo_comeco");
export const acervoLer = (caminho: string, ordem: string, desce: boolean) => soNoApp<ArrayBuffer>("acervo_ler", { caminho, ordem, desce });
/** O que a pessoa digitou vira pasta, e o nome do arquivo se era um. */
export const acervoResolver = (texto: string, de: string) => soNoApp<Comeco>("acervo_resolver", { texto, de });
export const acervoLugares = () => (noApp ? invoke<Lugar[]>("acervo_lugares") : Promise.resolve([]));
export const acervoTipos = (finais: string[]) => (noApp ? invoke<Record<string, string>>("acervo_tipos", { finais }) : Promise.resolve({}));
export const acervoMiniatura = (caminho: string, lado: number) => soNoApp<ArrayBuffer>("acervo_miniatura", { caminho, lado });
/** As pastas abertas, para voltarem se o navegador embutido cair. */
export const acervoLembrar = (abas: string[], atual: number) => mandar("acervo_lembrar", { abas, atual });
export const acervoOlhar = (pastas: string[]) => mandar("acervo_olhar", { pastas });
/** Devolve um caminho quando era atalho para uma pasta. */
export const acervoExecutar = (acao: "abrir" | "com" | "admin" | "propriedades" | "explorer" | "terminal", caminho: string) => soNoApp<string | null>("acervo_executar", { acao, caminho });
export const acervoJanela = (acao: "minimizar" | "maximizar" | "cheia" | "fechar") => mandar("acervo_janela", { acao });
export const acervoRamos = (caminho: string) => soNoApp<Ramo[]>("acervo_ramos", { caminho });
export const acervoRecentes = () => (noApp ? invoke<RecenteDoWindows[]>("acervo_recentes") : Promise.resolve([]));
/** No acesso rápido do próprio Windows. */
export const acervoFixar = (caminho: string, sim: boolean) => soNoApp<void>("acervo_fixar", { caminho, sim });
/** Tira dos recentes, sem mexer no arquivo. */
export const acervoEsquecer = (caminho: string) => soNoApp<void>("acervo_esquecer", { caminho });
/** `endereco` só vale para este arquivo, e só nas janelas do Acervo. */
export interface Visto { tipo: "pasta" | "imagem" | "video" | "audio" | "pdf" | "fonte" | "texto" | "miniatura" | "caixa"; endereco: string; texto: string; cortado: boolean; tam: number; data: number }
export const acervoVer = (caminho: string) => soNoApp<Visto>("acervo_ver", { caminho });
/** Nome e valor, como o Windows escreve: "Duração", "00:03:21". */
export const acervoDetalhes = (caminho: string) => (noApp ? invoke<[string, string][]>("acervo_detalhes", { caminho }) : Promise.resolve([]));
/** `itens` são os caminhos de dentro da Lixeira. */
export const acervoLixeira = (acao: "voltar" | "apagar" | "esvaziar", itens: string[] = []) => soNoApp<number>("acervo_lixeira", { acao, itens });
/** Procura nas pastas de dentro. Devolve o número da busca, e os achados vêm por `acervoAchados`, até a marca de "procurando" sair. */
export const acervoBuscar = (caminho: string, texto: string) => soNoApp<number>("acervo_buscar", { caminho, texto });
export const acervoAchados = (id: number, ordem: string, desce: boolean, espera: boolean) => soNoApp<ArrayBuffer>("acervo_achados", { id, ordem, desce, espera });
export const acervoPararBusca = () => mandar("acervo_parar_busca");
export interface Soma { tam: number; arquivos: number; pastas: number; /** Pastas que não deixaram ler. */ negadas: number }
/** Soma tudo que tem dentro. Nulo quando `acervoPararDeMedir` chegou antes. */
export const acervoMedir = (caminho: string) => soNoApp<Soma | null>("acervo_medir", { caminho });
export const acervoPararDeMedir = () => mandar("acervo_parar_de_medir");
/** Guarda a senha do compactado, só na memória e só até o Vitral fechar. */
export const acervoSenha = (caminho: string, senha: string) => mandar("acervo_senha", { caminho, senha });
/** Sem `quais` sai tudo; sem `destino` vai para o lado do compactado. */
export const acervoExtrair = (arquivo: string, quais: string[], destino = "") => soNoApp<number>("acervo_extrair", { arquivo, quais, destino });
export const acervoCompactar = (itens: string[], sete: boolean) => soNoApp<number>("acervo_compactar", { itens, sete });
export const acervoVisitou = (caminho: string) => mandar("acervo_visitou", { caminho });
/** Estes devolvem o número da tarefa. O resultado chega depois, em `obra-fim`. */
export const acervoMexer = (acao: "copiar" | "mover" | "atalho", fontes: string[], destino: string) => soNoApp<number>("acervo_mexer", { acao, fontes, destino });
export const acervoSoltar = (acao: string, destino: string) => soNoApp<number>("acervo_soltar", { acao, destino });
export const acervoColar = (destino: string, atalho = false) => soNoApp<number>("acervo_colar", { destino, atalho });
export const acervoApagar = (itens: string[], deVez: boolean) => soNoApp<number>("acervo_apagar", { itens, deVez });
export const acervoDesfazer = (refazer: boolean) => soNoApp<number>("acervo_desfazer", { refazer });
export const acervoCopiar = (caminhos: string[], recortar: boolean) => soNoApp<void>("acervo_copiar", { caminhos, recortar });
export const acervoObra = (id: number, acao: "parar" | "seguir" | "cancelar") => mandar("acervo_obra", { id, acao });
export const acervoResponder = (id: number, escolha: "substituir" | "pular" | "ambos" | null) => mandar("acervo_responder", { id, escolha });
export const acervoInsistir = (id: number) => soNoApp<void>("acervo_insistir", { id });
export const acervoRenomear = (itens: string[], nome: string) => soNoApp<string[]>("acervo_renomear", { itens, nome });
export const acervoNovo = (pasta: string, tipo: "pasta" | "texto") => soNoApp<string>("acervo_novo", { pasta, tipo });
/** Só volta quando o arrasto acaba. */
export const acervoArrastar = (caminhos: string[]) => soNoApp<void>("acervo_arrastar", { caminhos });
export const acervoAlvo = (alvo: string | null) => mandar("acervo_alvo", { alvo });
export const acervoMenu = (alvos: string[], fundo: boolean, mais: boolean) => mandar("acervo_menu", { alvos, fundo, mais });
export const acervoDisco = (acao: "formatar" | "ejetar", disco: string) => soNoApp<void>("acervo_disco", { acao, disco });
export const acervoTitulo = (titulo: string) => mandar("acervo_titulo", { titulo });
export const mostrarJanela = () => mandar("mostrar");
export const fecharJanela = () => mandar("fechar");
/** Só os avisos para todos e os desta janela. O `listen` solto ouve também os das outras, e o dock de uma tela seguia o da outra. */
export function ouvir<E extends keyof Eventos>(evento: E, fn: (v: Eventos[E]) => void) { if (noApp) void getCurrentWebviewWindow().listen<Eventos[E]>(evento, (e) => fn(e.payload)); }

// ---------- Palco ----------
export interface Jogo { id: string; nome: string; loja: string; icone: string; capa: string | null; fundo: string | null; logo: string | null; deitada: string | null; minutos: number | null; ultima: number | null; pasta: string; mouse: boolean }
/** `painel` é só a parte que abre por cima de um programa, e `frente` é esse programa. */
export interface EstadoDoPalco { painel: boolean; ligado: boolean; bateria: number | null; mouse: boolean; exclusivo: boolean; frente: [number, string] | null }
const palcoExemplo: EstadoDoPalco = { painel: false, ligado: true, bateria: 2, mouse: false, exclusivo: false, frente: null };
/** De 0 a 1. Sem quadros, `falta` diz se não há o serviço do Pulso ou se ele é de antes. */
export interface Medidas { fps: number | null; falta: "sem" | "velho" | null; placa: number | null; grausPlaca: number | null; processador: number | null; grausProcessador: number | null }
export const palcoMedidas = () => (noApp ? invoke<Medidas>("palco_medidas") : Promise.resolve<Medidas>({ fps: 87, falta: null, placa: 0.67, grausPlaca: 61, processador: 0.32, grausProcessador: 58 }));
export const palcoGravar = () => (noApp ? invoke<void>("palco_gravar") : Promise.resolve());
export const contadorPronto = () => mandar("contador_pronto");
export const palcoAbrir = () => mandar("palco_abrir");
export const palcoPronto = () => (noApp ? invoke<EstadoDoPalco>("palco_pronto") : Promise.resolve(palcoExemplo));
export const palcoMostrar = () => mandar("palco_mostrar");
export const palcoEsconder = () => mandar("palco_esconder");
export const palcoInteiro = () => mandar("palco_inteiro");
export const palcoMouse = (sim: boolean) => mandar("palco_mouse", { sim });
export const palcoJogos = () => (noApp ? invoke<Jogo[]>("palco_jogos") : Promise.resolve<Jogo[]>([{ id: "a", nome: "Um jogo de exemplo", loja: "Steam", icone: "", capa: null, fundo: null, logo: null, deitada: null, minutos: 393, ultima: Date.now() / 1000 - 9e4, pasta: "", mouse: false }]));
export const palcoJogar = (id: string, mouse: boolean) => (noApp ? invoke<void>("palco_jogar", { id, mouse }) : Promise.resolve());
export const palcoFecharPrograma = () => mandar("palco_fechar_programa");
export const palcoIr = (h: number) => mandar("palco_ir", { h });

// ---------- Mural ----------
export interface EstadoDoMural { telas: { largura: number; altura: number; estado: "tocando" | "parado" | "abrindo" | ""; erro: string }[]; engine: boolean; riva: boolean }
export interface Galeria { itens: { arquivo: string; nome: string; mini: string; steam: boolean; cena: boolean; pagina: boolean }[]; cenas: number }
export interface OpcaoDoMural { nome: string; texto: string; tipo: "bool" | "slider" | "combo" | "color" | "textinput" | "file" | "imagem" | "atalho" | "group"; valor: unknown; padrao: unknown; min: number; max: number; passo: number; escolhas: { nome: string; valor: unknown }[]; condicao: string }
export const muralOpcoes = (arquivo: string) => (noApp ? invoke<OpcaoDoMural[]>("mural_opcoes", { arquivo }) : Promise.resolve<OpcaoDoMural[]>([]));
export const muralOpcao = (arquivo: string, nome: string, valor: unknown) => mandar("mural_opcao", { arquivo, nome, valor });
export const muralAjuste = (arquivo: string, ajuste: Ajuste | null) => mandar("mural_ajuste", { arquivo, ajuste });
export const muralEstado = () => (noApp ? invoke<EstadoDoMural>("mural_estado") : Promise.resolve<EstadoDoMural>({ telas: [{ largura: 1920, altura: 1080, estado: "", erro: "" }], engine: false, riva: false }));
export const muralGaleria = () => (noApp ? invoke<Galeria>("mural_galeria") : Promise.resolve<Galeria>({ itens: [], cenas: 0 }));
/** Mostra a tela de aprovação do Windows. */
export const muralRiva = () => mandar("mural_riva");
/** Mostra a tela de descanso sem trancar o PC. */
export const descansoVer = () => mandar("descanso_ver");
/** Põe uma foto do papel de parede dela atrás da senha do Windows. */
export const descansoFoto = () => mandar("descanso_foto");
export const muralEscolher = (pasta: boolean, qualquer = false) => invoke<string | null>("mural_escolher", { pasta, qualquer });

// ---------- Pulso ----------
/** Criado em milésimos desde 1970: junto com o número, diz que é o mesmo processo. */
export interface Um { pid: number; pai: number; criado: number; arquivo: string; nome: string; cpu: number; mem: number; es: number; gpu: number; alcas: number; threads: number; suspenso: boolean; grupo: number; /** Só quando não é o do grupo. */ exe?: string; servicos?: string[]; janelas?: string[]; travado?: number }
export interface GrupoDoPulso { chave: string; nome: string; exe: string; tipo: "app" | "fundo" | "windows" }
export interface DiscoDoPc { nome: string; uso: number; le: number; grava: number; leituras: number; gravacoes: number; /** Em milésimos. */ esperaLe: number; esperaGrava: number; fila: number; graus: number | null }
export interface FichaDaPlaca { driver: string; bios: string; nucleos: number | null; barramento: number | null; mhzMax: number | null; mhzMemMax: number | null; pcieMax: [number, number] | null; wattsMax: number | null }
export interface PlacaDeVideo { nome: string; uso: number; mem: number; memTotal: number; graus: number | null; watts: number | null; mhz: number | null; mhzMem: number | null; ventoinha: number | null; /** Geração e pistas. */ pcie: [number, number] | null; estado: number | null; motores: [string, number][]; ficha: FichaDaPlaca | null }
export interface Maquina { cpu: number; nucleos: number[]; cpuNome: string; mhz: number; mem: number; memTotal: number; cache: number; confirmada: number; confirmadaMax: number; discos: DiscoDoPc[]; desce: number; sobe: number; gpu: PlacaDeVideo | null; threads: number; alcas: number; ligadoMs: number; nucleo: number; trocas: number; interrupcoes: number; fila: number; detalhe: { modificada: number; espera: number; livre: number; nucleoPag: number; nucleoFixa: number; faltas: number; doDisco: number }; trabalho: { desceu: number; subiu: number; pacDesce: number; pacSobe: number; erros: number; perdidos: number }; cpuGraus: number | null; cpuWatts: number | null }
export interface Leitura { processos: Um[]; grupos: GrupoDoPulso[]; pc: Maquina; /** Por processo: lê, grava, baixa e envia, em bytes por segundo. Nulo sem o modo administrador. */ trafego: Record<number, [le: number, grava: number, desce: number, sobe: number]> | null; /** "driver", "processador" ou o motivo de não haver temperatura. */ falta: string; /** De cada núcleo, ou de cada bloco deles nos Ryzen. */ graus: number[]; blocos: boolean }
export interface Pente { lugar: string; canal: string; tamanho: number; tipo: string; marca: string; modelo: string; mts: number; mtsMax: number; barramento: number; volts: number; fileiras: number }
/** O que o disco conta dele mesmo. Nulo é o que ele não diz, ou diz de um jeito que não dá para ter certeza. */
export interface SaudeDoDisco { falha: boolean; horas: number | null; ligou: number | null; vida: number | null; gravou: number | null; trocados: number | null; ruins: number | null; perdidas: number | null }
export interface UnidadeDoPc { nome: string; numero: number; modelo: string; firmware: string; tipo: string; total: number; setor: number; trim: boolean; saude: SaudeDoDisco | null; volumes: { letra: string; nome: string; sistema: string; total: number; livre: number }[] }
export interface RedeDoPc { nome: string; conexao: string; wifi: boolean; vel: number; ipv4: string[]; ipv6: string[]; mascara: string; roteador: string[]; dns: string[]; dhcp: boolean; mac: string; mtu: number }
export interface Pecas { nucleos: number; logicos: number; cacheL1: number; cacheL2: number; cacheL3: number; encaixeCpu: string; base: number; virtualLigada: boolean; placaMae: string; bios: string; memoria: string; pentes: Pente[]; encaixes: number; mts: number; canais: number; barramento: number; banda: number; instalada: number; discos: UnidadeDoPc[]; rede: RedeDoPc }
export interface EstadoAdmin { instalado: boolean; velho: boolean; respondendo: boolean; driver: boolean; /** "nosso", o programa que já está lá, ou nada. */ gerente: string }
export interface DetalhesDoProcesso { exe: string; linha: string; empresa: string; versao: string; prioridade: string; eficiente: boolean; posso: boolean; doWindows: boolean }
export interface FimDeProcesso { feitos: number; negados: [number, number][]; falhas: string[] }
export interface Servico { id: string; nome: string; sobre: string; pid: number; estado: "rodando" | "parado" | "mudando"; inicio: string; para: boolean }
export interface ItemAoLigar { id: string; nome: string; comando: string; exe: string; app: string; ligado: boolean; origem: "registro" | "pasta" | "tarefa" | "loja"; doPc: boolean; admin: boolean; sumiu: boolean }
export interface PortaAberta { tipo: string; local: string; porta: number; remoto: string; estado: string; pid: number }
export interface QuemUsa { caminho: string; quem: { pid: number; criado: number; nome: string; exe: string; arquivos: string[]; quantos: number }[]; olhados: number; parcial: boolean; /** O que não deu para olhar sem administrador. */ semAcesso: number }
/** Processador, memória e placa de vídeo de 0 a 100, disco e rede em KB por segundo, o maior uso do processador no trecho, e os graus e watts, quando se sabe. */
export type PontoDoHistorico = [cpu: number, mem: number, gpu: number, disco: number, rede: number, pico: number, cpuGraus: number | null, gpuGraus: number | null, cpuWatts: number | null];
export const pulsoLer = () => invoke<Leitura>("pulso_ler");
export const pulsoAlvo = () => invoke<string | null>("pulso_alvo");
export const pulsoAbrir = (alvo: string | null = null) => mandar("pulso_abrir", { alvo });
export const pulsoPecas = () => invoke<Pecas>("pulso_pecas");
export const pulsoDetalhes = (pid: number, criado: number) => invoke<DetalhesDoProcesso>("pulso_detalhes", { pid, criado });
export const pulsoEncerrar = (alvos: [number, number][], filhos: boolean, admin: boolean) => invoke<FimDeProcesso>("pulso_encerrar", { alvos, filhos, admin });
export const pulsoFechar = (pids: number[]) => invoke<number>("pulso_fechar", { pids });
export const pulsoMexer = (pid: number, criado: number, acao: string, valor: string) => mandar("pulso_mexer", { pid, criado, acao, valor });
export const pulsoMostrar = (exe: string) => mandar("pulso_mostrar", { exe });
export const pulsoPreso = (caminho: string) => invoke<QuemUsa>("pulso_preso", { caminho });
export const pulsoPortas = () => invoke<PortaAberta[]>("pulso_portas");
export const pulsoServicos = () => invoke<Servico[]>("pulso_servicos");
export const pulsoServico = (id: string, acao: "iniciar" | "parar" | "reiniciar") => mandar("pulso_servico", { id, acao });
export const pulsoAoLigar = () => invoke<ItemAoLigar[]>("pulso_ao_ligar");
export const pulsoAoLigarMudar = (id: string, ligado: boolean) => mandar("pulso_ao_ligar_mudar", { id, ligado });
export const pulsoAdmin = () => (noApp ? invoke<EstadoAdmin>("pulso_admin") : Promise.resolve({ instalado: false, velho: false, respondendo: false, driver: false, gerente: "" }));
export const pulsoGerenteMudar = (ligado: boolean) => mandar("pulso_gerente_mudar", { ligado });
export const pulsoAdminMudar = (ligado: boolean) => mandar("pulso_admin_mudar", { ligado });
export const pulsoGrafico = (de: number, ate: number, pontos: number) => invoke<(PontoDoHistorico | null)[]>("pulso_grafico", { de, ate, pontos });
export const pulsoTrecho = (de: number, ate: number) => invoke<{ nome: string; cpu: number; pico: number; mem: number }[]>("pulso_trecho", { de, ate });
export const pulsoGuardado = () => (noApp ? invoke<{ dias: number; bytes: number; desde: number | null }>("pulso_guardado") : Promise.resolve({ dias: 0, bytes: 0, desde: null }));
export const pulsoApagar = () => mandar("pulso_apagar");
