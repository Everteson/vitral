// Conversa com o Rust. Fora do app (navegador, durante o desenho da tela) usa dados de exemplo.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import type { NomeIcone } from "./Icone.vue";
import type { App, Config, Parte } from "./config";

export interface Musica {
  titulo: string; artista: string; app: string; tocando: boolean;
  posicao: number; duracao: number; podeVoltar: boolean; podeAvancar: boolean; podeMover: boolean;
}
export interface Cartao { x: number; y: number; w: number; h: number; r: number }
export interface Aviso { id: number; app: string; appId: string; icone: string | null; titulo: string; texto: string; quando: number; /** Os botões dele. */ acoes: string[]; /** Ligação e despertador: fica até a pessoa responder. */ espera: boolean; importante: boolean }
export interface Nota { id: number; dia: string; hora: string; texto: string }
export interface Local { lat: number; lon: number; cidade: string | null }
export interface Som { volume: number; mudo: boolean; saidas: { id: string; nome: string; tipo: string; atual: boolean }[] }
export interface Monitor { id: number; brilho: number }
export interface Perfil { nome: string; foto: string | null; ligadoMs: number }
export interface Medida { nome: string; uso: number }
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
export interface Comeco { caminho: string; marcar: string | null; /** Quando são vários. */ marcados: string[]; abas: string[]; atual: number; aviso: string }
export interface Ramo { caminho: string; nome: string; /** Tem pasta dentro. */ abre: boolean }
export interface RecenteDoWindows { caminho: string; nome: string; quando: number }
export interface Obra { id: number; acao: string; nome: string; feitos: number; quantos: number; bytes: number; total: number; parada: boolean; ms: number }
interface LadoDaPergunta { tam: number; data: number }
export interface PerguntaDaObra { id: number; acao: string; quantos: number; nome: string; pasta: string; novo: LadoDaPergunta; antigo: LadoDaPergunta }
export interface FimDaObra { id: number; acao: string; feitos: number; pulados: number; quantasFalhas: number; falhas: { caminho: string; motivo: string }[]; negado: boolean; semLixeira: boolean; cancelada: boolean; destino: string; novos: string[]; desfaz: boolean }
export interface Arrasto { fase: "entra" | "passa" | "sai" | "solta"; x: number; y: number; quantos: number; acao: "" | "mover" | "copiar" | "atalho"; direito: boolean }
type Eventos = { arrasto: Arrasto; obras: Obra[]; "obra-pergunta": PerguntaDaObra; "obra-fim": FimDaObra; prancheta: string[]; lugares: null; "menu-pediu": string; disco: string | null; "pasta-mudou": string; "recado-saiu": number[]; marcar: [pasta: string, nomes: string[]]; maximizada: boolean; temas: null; "dock-itens": ItemDock[]; "dock-visivel": [dock: boolean, canto: boolean]; bandeja: IconeBandeja[]; iniciar: boolean; alternar: [lista: Opcao[], atual: number, vez: number]; "alternar-atual": number; "alternar-seta": [dx: number, dy: number]; recado: Aviso; musica: Musica; capa: string | null; onda: number[]; perto: boolean; config: Config };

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
export const avisosLer = () => (noApp ? invoke<Aviso[]>("avisos_ler") : Promise.resolve([]));
export const avisoFechar = (id: number) => mandar("aviso_fechar", { id });
export const avisosLimpar = () => mandar("avisos_limpar");
/** Clicar no aviso, ou num botão dele, faz o que faria no Windows. */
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
export const painelAlternar = (qual: "agenda" | "rapido" | "dash" | "avisos" | "notas", embaixo = false) => mandar("painel_alternar", { qual, embaixo });
export const perfilLer = () => (noApp ? invoke<Perfil>("perfil_ler") : Promise.resolve({ nome: "Pessoa", foto: null, ligadoMs: 18000000 }));
export const sistemaLer = () => (noApp ? invoke<Medida[]>("sistema_ler") : Promise.resolve([{ nome: "CPU", uso: 0.24 }, { nome: "RAM", uso: 0.43 }]));
export const appsListar = () => (noApp ? invoke<App[]>("apps_listar") : Promise.resolve([]));
export const appsSugerir = () => (noApp ? invoke<App[]>("apps_sugerir") : Promise.resolve([]));
export const appIcone = (id: string) => (noApp ? invoke<string | null>("app_icone", { id }) : Promise.resolve(null));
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
export const iniciarAlternar = () => mandar("iniciar_alternar");
export const partidaLer = () => (noApp ? invoke<boolean>("partida_ler") : Promise.resolve(false));
export const partidaMudar = (ligar: boolean) => mandar("partida_mudar", { ligar });
export const alternarMiniaturas = (vez: number, lugares: { h: number; x: number; y: number; w: number; a: number }[]) => mandar("alternar_miniaturas", { vez, lugares });
export const alternarIr = (i: number) => mandar("alternar_ir", { i });
export const alternarEscolher = (i: number) => mandar("alternar_escolher", { i });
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
export function ouvir<E extends keyof Eventos>(evento: E, fn: (v: Eventos[E]) => void) { if (noApp) void listen<Eventos[E]>(evento, (e) => fn(e.payload)); }
