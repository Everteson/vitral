<script setup lang="ts">
// A janela do Acervo, o nosso explorador de arquivos: abas em cima, barra, lateral e a pasta. O plano está em `docs/acervo.md`.
import { marcarLente } from "../cartoes";
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { config, mudar } from "../config";
import Icone, { type NomeIcone } from "../Icone.vue";
import IconeApp from "../IconeApp.vue";
import { acervoAbrir, acervoComeco, acervoDisco, acervoEsquecer, acervoMenu, acervoSoltar, acervoExecutar, acervoJanela, acervoTitulo, mostrarJanela, moverVidro, ouvir, pulsoAbrir } from "../ponte";
import { tema } from "../temas";
import { abas, abrirItens, acompanhar, atual, atualId, buscar, caminhoDe, dividido, dividir, dizer, eComputador, fecharAba, filtrar, ir, ler, LIXEIRA, mostradas, mudarJeito, novaAba, outroLado, passo, PC, podeBuscar, posicaoDe, quantos, recado, REDE, reler, restaurar as reabrir, semLugar, semPasta, subir, trocarAba, voltar, type Aba } from "./abas";
import Caminho from "./Caminho.vue";
import Detalhes from "./Detalhes.vue";
import Espiada from "./Espiada.vue";
import Ferramentas from "./Ferramentas.vue";
import Lateral from "./Lateral.vue";
import Obras from "./Obras.vue";
import Painel from "./Painel.vue";
import { cuidarDosLugares, discos, estaFixada, lugares, trocarFixada } from "./lugares";
import { eCaixa, finalDe, icone, inteiro, tamanho } from "./pasta";
import { comSenha } from "./senha";
import { esquecerSomas, medirUma, somaDe, temDentro } from "./somas";
import { apagar, colar, comecarNome, compactar, copiar, cuidarDasTarefas, desfazer, esvaziar, extrair, marcados, novo, restaurar, sobre, soltarMenu, versao } from "./tarefas";

const maximizada = ref(false), barraDoCaminho = ref<InstanceType<typeof Caminho>>(), filtro = ref<HTMLInputElement>(), caixas = ref<InstanceType<typeof Obras>>(), espiada = ref<InstanceType<typeof Espiada>>();
type UmPainel = InstanceType<typeof Painel>;
const paineis = new Map<number, UmPainel>(), guardar = (id: number, p: unknown) => { if (p) paineis.set(id, p as UmPainel); else paineis.delete(id); };
/** O painel onde a pessoa está: é nele que o teclado age. */
const itens = { get value() { return paineis.get(atualId.value); } };
const nomeDe = (c: string) => lugares.value.find((l) => l.caminho === c)?.nome ?? (c === PC ? "Este PC" : c === LIXEIRA ? "Lixeira" : c === REDE ? "Rede" : c ? c.slice(c.lastIndexOf("\\") + 1) || c : "Início");
/** Pasta de dentro de um compactado não existe para o Windows. */
const meu = (c: string): NomeIcone | null => (!c ? "casa" : c === PC || eComputador(c) ? "monitor" : c === LIXEIRA ? "lixeira" : c === REDE ? "cabo" : null);
const iconeDe = (a: Aba) => { const c = passo(a).caminho; return eCaixa(c) ? `tipo:${finalDe(c)}` : a.pasta?.leitura ? "tipo:pasta" : `exe:${c}`; };
const caminho = computed(() => (atual.value ? passo(atual.value).caminho : ""));

// ---------- janela ----------
// Borrão cheio, em qualquer tema: com menos, o texto de trás aparece nítido no meio dos nomes.
const vidro = () => moverVidro([{ x: 0, y: 0, w: innerWidth, h: innerHeight, r: tema.value.raioPainel }], 1, 0, tema.value.comVidro);
watch(tema, vidro); marcarLente(); ouvir("vidro", () => void vidro());
watch(() => nomeDe(caminho.value), (n) => { if (atual.value) void acervoTitulo(n); });
async function fechar(id = atualId.value) { if (!fecharAba(id)) await acervoJanela("fechar"); }
onMounted(async () => {
  ouvir("maximizada", (m) => (maximizada.value = m)); ouvir("menu-pediu", doMenuDoWindows);
  // Outro programa pediu para mostrar estes arquivos, e a pasta já está aberta aqui.
  ouvir("marcar", ([pasta, nomes]) => { const a = abas.find((x) => passo(x).caminho.toLowerCase() === pasta.toLowerCase() && !passo(x).busca); if (a) { atualId.value = a.id; a.filtro = ""; void ler(a, true, nomes); } }); cuidarDasTarefas();
  const comeco = await acervoComeco().catch(() => ({ caminho: "", marcar: null, marcados: [], abas: [], atual: 0, aviso: "", busca: "" }));
  // Com a pasta e os lugares prontos a janela já nasce cheia. Disco lento não segura ela.
  await Promise.race([Promise.all([comeco.abas.length ? reabrir(comeco.abas, comeco.atual) : novaAba(comeco.caminho, comeco.marcar), cuidarDosLugares()]), new Promise((r) => setTimeout(r, 400))]);
  acompanhar();
  await nextTick(); itens.value?.focar(); await vidro(); await mostrarJanela();
  if (comeco.aviso) dizer(comeco.aviso);
  if (comeco.busca) { atual.value.filtro = comeco.busca; buscar(atual.value, comeco.busca); }
  if (comeco.marcados.length) void ler(atual.value, true, comeco.marcados);
});

// ---------- teclado e mouse ----------
const daJanela: Record<string, () => unknown> = {
  "C+t": () => novaAba(), "C+w": () => fechar(), "C+n": () => acervoAbrir(caminho.value), "C+l": () => barraDoCaminho.value?.editar(), "A+d": () => barraDoCaminho.value?.editar(), "C+f": () => filtro.value?.select(), F3: () => filtro.value?.select(),
  "C+Tab": () => trocarAba(1), "CS+Tab": () => trocarAba(-1), "A+ArrowLeft": () => voltar(atual.value, -1), "A+ArrowRight": () => voltar(atual.value, 1), "A+ArrowUp": () => subir(atual.value), Backspace: () => voltar(atual.value, -1), F5: () => { esquecerSomas(); void reler(atual.value); }, "C+r": () => daJanela.F5(), "C+\\": dividir, F6: outroLado, "A+p": () => mudar({ acervo: { painel: !config.value.acervo.painel } }),
  "C+h": () => mudar({ acervo: { ocultos: !config.value.acervo.ocultos } }), "C+1": () => mudarJeito(atual.value, { vista: "lista" }), "C+2": () => mudarJeito(atual.value, { vista: "grade" }),
};
/** Num campo de texto, estas teclas são do texto. */
const dosArquivos: Record<string, () => unknown> = { "C+c": () => copiar(false), "C+x": () => copiar(true), "C+v": () => colar(), "C+z": () => desfazer(false), "C+y": () => desfazer(true), "CS+z": () => desfazer(true), "CS+n": () => novo("pasta"), Delete: () => apagar(false), "S+Delete": () => apagar(true), F2: comecarNome };
addEventListener("keydown", (e) => {
  if (caixas.value?.tecla(e) || espiada.value?.tecla(e)) return;
  if (menu.value && e.key === "Escape") { menu.value = null; e.preventDefault(); return; }
  const letra = e.key.length === 1 ? e.key.toLowerCase() : e.key, chave = `${e.ctrlKey ? "C" : ""}${e.altKey ? "A" : ""}${e.shiftKey ? "S" : ""}`, nome = chave ? `${chave}+${letra}` : letra, acao = daJanela[nome];
  const escrevendo = e.target instanceof HTMLInputElement;
  if (!escrevendo && dosArquivos[nome]) { e.preventDefault(); void dosArquivos[nome](); return; }
  if (acao && !(escrevendo && (letra === "Backspace" || letra === "ArrowLeft" || letra === "ArrowRight"))) { e.preventDefault(); void acao(); return; }
  // O navegador embutido tem atalhos dele, como imprimir e zoom, que aqui não fazem sentido.
  if (e.ctrlKey && "pguj+-=0".includes(letra) || ["F7", "F11", "F12"].includes(e.key)) e.preventDefault();
  if (escrevendo) return;
  if (e.key === "Enter" && e.altKey) { e.preventDefault(); return propriedades(); }
  if (e.target instanceof HTMLButtonElement && (e.key === "Enter" || e.key === " ")) return;
  if (itens.value?.tecla(e)) e.preventDefault();
  else if (e.key === " " && !e.ctrlKey) { e.preventDefault(); espiar(); }
});
// Os botões do lado do mouse.
addEventListener("mouseup", (e) => { if (e.button === 3 || e.button === 4) { e.preventDefault(); voltar(atual.value, e.button === 3 ? -1 : 1); } });
addEventListener("wheel", (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
// O filtro anda junto com a digitação, uma vez por quadro.
let quadro = 0;
watch(() => atual.value?.filtro, () => { cancelAnimationFrame(quadro); const a = atual.value; quadro = requestAnimationFrame(() => { if (a) filtrar(a); }); });
function teclaDoFiltro(e: KeyboardEvent) {
  if (e.key === "Escape") { const a = atual.value; if (passo(a).busca) buscar(a, ""); else a.filtro = ""; itens.value?.focar(); }
  else if (e.key === "Enter") { e.preventDefault(); buscar(atual.value, atual.value.filtro); itens.value?.focar(); }
  else if (e.key === "ArrowDown") { e.preventDefault(); itens.value?.focar(); itens.value?.tecla(new KeyboardEvent("keydown", { key: "Home" })); }
}

// ---------- espiada ----------
/** Vazio é o item com foco na lista. Com caminho é um recente do Início, que não tem próximo. */
const espiando = ref<string | null>(null);
const espiado = computed(() => {
  if (espiando.value === null) return null;
  const a = atual.value, p = a.pasta, i = a.foco;
  if (espiando.value) return { caminho: espiando.value, icone: `tipo:${finalDe(espiando.value)}`, nuvem: false, onde: "", sobre: "" };
  if (!p || i < 0 || i >= p.n) return null;
  return { caminho: caminhoDe(a, i), icone: icone(p, i, p.nome(i), caminho.value), nuvem: p.naNuvem(i), onde: `${inteiro(posicaoDe(a, i) + 1)} de ${inteiro(quantos(a))}`, sobre: p.ePasta(i) ? "" : tamanho(p.tam[i]) };
});
const somaEspiada = computed(() => (espiado.value ? somaDe(espiado.value.caminho) : undefined));
watch(() => (espiado.value && atual.value.pasta && !espiando.value && atual.value.pasta.ePasta(atual.value.foco) ? espiado.value.caminho : ""), (c) => medirUma(c));
const espiar = () => { const a = atual.value; if (a.pasta && a.foco < 0 && quantos(a)) itens.value?.tecla(new KeyboardEvent("keydown", { key: "Home" })); if (a.foco >= 0) espiando.value = ""; };
function fecharEspiada() { espiando.value = null; itens.value?.focar(); }
const andarEspiada = (n: number) => { if (!espiando.value) itens.value?.tecla(new KeyboardEvent("keydown", { key: atual.value.vista === "grade" ? (n > 0 ? "ArrowRight" : "ArrowLeft") : n > 0 ? "ArrowDown" : "ArrowUp" })); };
const abrirEspiado = () => { const c = espiando.value; if (c) void executar("abrir", c); else void abrirItens(atual.value, [atual.value.foco]); };
watch([caminho, atualId], () => (espiando.value = null));

// ---------- menu ----------
interface Linha { nome: string; icone: NomeIcone; fazer: () => unknown; separa?: boolean }
/** `topo` são os botões de copiar, colar e afins, numa linha só. */
const menu = ref<{ x: number; y: number; topo: Linha[]; linhas: Linha[] } | null>(null);
const executar = (acao: Parameters<typeof acervoExecutar>[0], c: string) => comSenha(c, () => acervoExecutar(acao, c)).catch(dizer);
const copiarTexto = (t: string) => navigator.clipboard.writeText(t).then(() => dizer("Caminho copiado."), dizer);
const propriedades = () => { const a = atual.value; void executar("propriedades", a.foco >= 0 && a.pasta && a.marcados.size ? caminhoDe(a, a.foco) : caminho.value); };
const daPasta = (c: string): Linha[] => [
  { nome: "Abrir em outra aba", icone: "mais", fazer: () => novaAba(c, null, false) }, { nome: "Abrir em outra janela", icone: "janelas", fazer: () => acervoAbrir(c) },
  { nome: estaFixada(c) ? "Tirar do acesso rápido" : "Fixar no acesso rápido", icone: "fixar", fazer: () => trocarFixada(c), separa: true }, { nome: "Abrir no Terminal", icone: "terminal", fazer: () => executar("terminal", c) },
];
const noFim = (c: string): Linha[] => [{ nome: "Copiar o caminho", icone: "legenda", fazer: () => copiarTexto(c), separa: true }, ...(/^([a-z]:|\\\\)/i.test(c) && c.length > 3 ? [{ nome: "Quem está usando?", icone: "pulso" as const, fazer: () => pulsoAbrir(c) }] : []), { nome: "Propriedades", icone: "engrenagem", fazer: () => executar("propriedades", c) }];
const maisDoWindows = (v: string[], fundo = false): Linha => ({ nome: "Mais opções do Windows", icone: "reticencias", fazer: () => acervoMenu(v, fundo, false) });
function abrirMenu(e: { clientX: number; clientY: number }, linhas: Linha[], topo: Linha[] = []) { menu.value = { x: Math.min(e.clientX, innerWidth - 262), y: Math.max(8, Math.min(e.clientY, innerHeight - linhas.length * 34 - (topo.length ? 48 : 0) - 40)), linhas, topo }; }
const mexer = (tem: boolean): Linha[] => [...(tem ? [{ nome: "Recortar", icone: "recortar", fazer: () => copiar(true) }, { nome: "Copiar", icone: "copiar", fazer: () => copiar(false) }] as Linha[] : []), { nome: "Colar", icone: "colar", fazer: () => colar() }, ...(tem ? [{ nome: "Renomear", icone: "renomear", fazer: comecarNome }, { nome: "Mandar para a Lixeira", icone: "lixeira", fazer: () => apagar(false) }] as Linha[] : [])];
/** O menu do Windows devolve o que nós fazemos melhor, para passar pelo nosso desfazer. */
function doMenuDoWindows(v: string) { if (v.startsWith("erro:")) dizer(v.slice(5)); else ({ rename: comecarNome, delete: () => apagar(false), cut: () => copiar(true), copy: () => copiar(false), paste: () => colar() } as Record<string, () => unknown>)[v]?.(); }
watch(soltarMenu, (s) => { if (!s) return; const vai = (acao: string) => () => acervoSoltar(acao, s.destino).catch(dizer); abrirMenu({ clientX: s.x, clientY: s.y }, [{ nome: "Copiar aqui", icone: "copiar", fazer: vai("copiar") }, { nome: "Mover aqui", icone: "recortar", fazer: vai("mover") }, { nome: "Criar atalho aqui", icone: "app", fazer: vai("atalho") }]); soltarMenu.value = null; });
function menuDaLista(e: MouseEvent, i: number) {
  const a = atual.value, p = a.pasta;
  if (!p) return;
  if (p.lixeira) {
    if (i < 0) return abrirMenu(e, [{ nome: "Esvaziar a Lixeira", icone: "lixeira", fazer: esvaziar }, { nome: "Atualizar", icone: "reiniciar", fazer: () => reler(a) }]);
    return abrirMenu(e, [{ nome: "Restaurar", icone: "desfazer", fazer: restaurar }, ...(a.marcados.size === 1 ? [{ nome: "Espiar (Espaço)", icone: "busca", fazer: espiar }] as Linha[] : []), { nome: "Apagar de vez", icone: "lixeira", fazer: () => apagar(true), separa: true }]);
  }
  if (semLugar(caminho.value)) return i < 0 ? abrirMenu(e, [{ nome: "Atualizar", icone: "reiniciar", fazer: () => reler(a) }]) : abrirMenu(e, [{ nome: "Abrir", icone: "avancar", fazer: () => abrirItens(a, [i]) }, ...daPasta(caminhoDe(a, i)).slice(0, 3), { nome: "Copiar o caminho", icone: "legenda", fazer: () => copiarTexto(caminhoDe(a, i)), separa: true }]);
  if (p.leitura) {
    const tirar: Linha = { nome: i < 0 || !a.marcados.size ? "Extrair tudo" : "Extrair", icone: "caixa", fazer: extrair }, c = i < 0 ? caminho.value : caminhoDe(a, i), so = i >= 0 && a.marcados.size === 1;
    if (i < 0) a.marcados = new Set();
    return abrirMenu(e, [...(so ? [{ nome: "Abrir", icone: "avancar", fazer: () => abrirItens(a, [i]) }] as Linha[] : []), ...(so && !p.ePasta(i) ? [{ nome: "Espiar (Espaço)", icone: "busca", fazer: espiar }, { nome: "Abrir com…", icone: "app", fazer: () => executar("com", c) }] as Linha[] : []), tirar, ...(i < 0 ? [{ nome: a.vista === "lista" ? "Ver em grade" : "Ver em lista", icone: a.vista === "lista" ? "grade" : "lista", fazer: () => mudarJeito(a, { vista: a.vista === "lista" ? "grade" : "lista" }) }] as Linha[] : []), { nome: "Copiar o caminho", icone: "legenda", fazer: () => copiarTexto(c), separa: true }, { nome: "Propriedades", icone: "engrenagem", fazer: () => executar("propriedades", c) }], i < 0 ? [] : [{ nome: "Copiar", icone: "copiar", fazer: () => copiar(false) }]);
  }
  if (e.shiftKey) return void acervoMenu(i < 0 ? [caminho.value] : marcados(a), i < 0, true);
  if (i < 0) {
    return abrirMenu(e, [
      { nome: "Nova pasta", icone: "pasta", fazer: () => novo("pasta") }, { nome: "Novo documento de texto", icone: "legenda", fazer: () => novo("texto") }, { nome: "Colar como atalho", icone: "app", fazer: () => colar(caminho.value, true), separa: true },
      { nome: "Atualizar", icone: "reiniciar", fazer: () => ler(a, true) }, { nome: a.vista === "lista" ? "Ver em grade" : "Ver em lista", icone: a.vista === "lista" ? "grade" : "lista", fazer: () => mudarJeito(a, { vista: a.vista === "lista" ? "grade" : "lista" }) },
      { nome: config.value.acervo.ocultos ? "Esconder os ocultos" : "Mostrar os ocultos", icone: "busca", fazer: daJanela["C+h"] }, ...daPasta(caminho.value).slice(2), ...noFim(caminho.value), maisDoWindows([caminho.value], true)], mexer(false));
  }
  const c = caminhoDe(a, i), apertar: Linha[] = [{ nome: "Compactar em ZIP", icone: "caixa", fazer: () => compactar(false), separa: true }, { nome: "Compactar em 7z", icone: "caixa", fazer: () => compactar(true) }];
  if (a.marcados.size > 1) return abrirMenu(e, [{ nome: `Abrir os ${a.marcados.size}`, icone: "avancar", fazer: () => abrirItens(a, [...a.marcados]) }, { nome: "Copiar os caminhos", icone: "legenda", fazer: () => copiarTexto([...a.marcados].map((m) => caminhoDe(a, m)).join("\r\n")), separa: true }, ...apertar, maisDoWindows(marcados(a))], mexer(true));
  if (p.achados) { const corte = c.lastIndexOf("\\"); apertar.unshift({ nome: "Abrir o local", icone: "pasta", fazer: () => ir(a, c.slice(0, corte).replace(/^([a-z]:)$/i, "$1\\"), c.slice(corte + 1)), separa: true }); }
  const abrir: Linha = { nome: "Abrir", icone: "avancar", fazer: () => abrirItens(a, [i]) }, ver: Linha = { nome: "Espiar (Espaço)", icone: "busca", fazer: espiar };
  if (p.ePasta(i)) return abrirMenu(e, [abrir, ...daPasta(c), ...apertar, ...noFim(c), maisDoWindows([c])], mexer(true));
  if (eCaixa(p.nome(i))) return abrirMenu(e, [abrir, ver, { nome: "Extrair aqui", icone: "caixa", fazer: extrair }, { nome: "Abrir no programa dele", icone: "app", fazer: () => executar("abrir", c) }, { nome: "Abrir com…", icone: "app", fazer: () => executar("com", c) }, ...noFim(c), maisDoWindows([c])], mexer(true));
  const programa = [".exe", ".bat", ".cmd", ".msi", ".lnk"].includes(finalDe(p.nome(i)));
  abrirMenu(e, [abrir, ver, programa ? { nome: "Abrir como administrador", icone: "cadeado", fazer: () => executar("admin", c) } : { nome: "Abrir com…", icone: "app", fazer: () => executar("com", c) }, ...apertar, ...noFim(c), maisDoWindows([c])], mexer(true));
}
function menuDoLugar(e: MouseEvent, c: string) {
  const abrir: Linha = { nome: "Abrir", icone: "avancar", fazer: () => ir(atual.value, c) }, disco = discos().find((l) => l.caminho === c);
  if (c === LIXEIRA) return abrirMenu(e, [abrir, ...daPasta(c).slice(0, 2), { nome: "Esvaziar a Lixeira", icone: "lixeira", fazer: esvaziar, separa: true }]);
  if (c === REDE || eComputador(c)) return abrirMenu(e, [abrir, ...daPasta(c).slice(0, 2)]);
  // Celular por cabo ainda é com ele.
  if (semPasta(c)) return abrirMenu(e, [abrir, ...daPasta(c).slice(0, 2), { nome: "Abrir no Explorer do Windows", icone: "painel", fazer: () => executar("explorer", c ? "shell:MyComputerFolder" : "shell:::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}"), separa: true }]);
  const doDisco: Linha[] = disco ? [...(disco.tipo === "solto" || disco.tipo === "cd" ? [{ nome: "Ejetar", icone: "ejetar", fazer: () => acervoDisco("ejetar", c).catch(dizer), separa: true }] as Linha[] : []), ...(disco.tipo === "rede" ? [] : [{ nome: "Formatar…", icone: "disco", fazer: () => acervoDisco("formatar", c).catch(dizer) }] as Linha[])] : [];
  abrirMenu(e, [abrir, ...daPasta(c), ...doDisco, ...noFim(c), maisDoWindows([c])]);
}
const menuDoRecente = (e: MouseEvent, c: string) => abrirMenu(e, [{ nome: "Abrir", icone: "avancar", fazer: () => executar("abrir", c) }, { nome: "Espiar", icone: "busca", fazer: () => (espiando.value = c) }, { nome: "Abrir o local", icone: "pasta", fazer: () => ir(atual.value, c.slice(0, c.lastIndexOf("\\")).replace(/^([a-z]:)$/i, "$1\\"), c.slice(c.lastIndexOf("\\") + 1)) }, { nome: "Copiar", icone: "copiar", fazer: () => copiar(false, [c]) }, { nome: "Tirar dos recentes", icone: "fechar", fazer: () => acervoEsquecer(c).then(() => versao.value++, dizer) }, ...noFim(c), maisDoWindows([c])]);
const opcoesDoWindows = () => { const v = marcados(); void acervoMenu(v.length ? v : [caminho.value], !v.length, false); };
const embaixo = (e: MouseEvent, linhas: Linha[]) => { const r = (e.currentTarget as HTMLElement | null ?? (e.target as HTMLElement).closest("button"))!.getBoundingClientRect(); abrirMenu({ clientX: r.left, clientY: r.bottom + 4 }, linhas); };

// ---------- rodapé ----------
const resumo = computed(() => {
  const a = atual.value, p = a?.pasta;
  if (!p) return "";
  const n = quantos(a), t = a.filtrados ? `${inteiro(n)} de ${inteiro(p.n)} itens` : `${inteiro(n)} ${n === 1 ? "item" : "itens"}`, m = a.marcados;
  if (!m.size) return t;
  let soma = 0, pasta = false;
  for (const i of m) if (p.ePasta(i)) pasta = true; else soma += p.tam[i];
  return `${t}, ${inteiro(m.size)} ${m.size === 1 ? "marcado" : "marcados"}${soma || !pasta ? ` (${tamanho(soma)}${pasta ? " sem as pastas" : ""})` : ""}`;
});
const livre = computed(() => { const l = lugares.value.find((d) => d.total && caminho.value.toUpperCase().startsWith(d.caminho.toUpperCase())); return l ? `${tamanho(l.livre)} livres em ${l.caminho.slice(0, 2)}` : ""; });
</script>

<template>
  <div v-if="atual" class="acervo placa" :class="{ maximizada, 'com-detalhes': config.acervo.painel }" @pointerdown.capture="($event.target as HTMLElement).closest('.menu-acervo') || (menu = null)" @contextmenu.prevent>
    <header class="abas-acervo" data-tauri-drag-region>
      <div class="lista-abas" role="tablist" data-tauri-drag-region>
        <div v-for="a in abas" :key="a.id" class="aba" role="tab" :class="{ atual: a.id === atualId, 'ao-lado': dividido?.includes(a.id), solta: sobre === passo(a).caminho && a.id !== atualId }" :data-aba="a.id" :data-solta="semLugar(passo(a).caminho) && passo(a).caminho !== LIXEIRA ? undefined : passo(a).caminho" :aria-selected="a.id === atualId" :title="passo(a).caminho" @pointerdown.left="atualId = a.id" @auxclick.middle="fechar(a.id)">
          <IconeApp v-if="!meu(passo(a).caminho)" :key="passo(a).caminho" :id="iconeDe(a)" :tamanho="16" /><Icone v-else :nome="meu(passo(a).caminho)!" :tamanho="16" />
          <span>{{ nomeDe(passo(a).caminho) }}</span><button aria-label="Fechar aba" @pointerdown.stop @click.stop="fechar(a.id)"><Icone nome="fechar" :tamanho="10" /></button>
        </div>
        <button class="nova-aba" aria-label="Nova aba" title="Nova aba (Ctrl + T)" @click="novaAba()"><Icone nome="mais" :tamanho="14" /></button>
      </div>
      <div class="botoes-janela">
        <button aria-label="Minimizar" @click="acervoJanela('minimizar')"><Icone nome="minimizar" :tamanho="14" /></button>
        <button :aria-label="maximizada ? 'Restaurar' : 'Maximizar'" @click="acervoJanela('maximizar')"><Icone :nome="maximizada ? 'restaurar' : 'maximizar'" :tamanho="14" /></button>
        <button class="x" aria-label="Fechar" @click="acervoJanela('fechar')"><Icone nome="fechar" :tamanho="14" /></button>
      </div>
    </header>

    <div class="barra-acervo">
      <button aria-label="Voltar" title="Voltar (Alt + ←)" :disabled="!atual.onde" @click="voltar(atual, -1)"><Icone nome="esquerda" :tamanho="18" /></button>
      <button aria-label="Avançar" title="Avançar (Alt + →)" :disabled="atual.onde >= atual.passos.length - 1" @click="voltar(atual, 1)"><Icone nome="direita" :tamanho="18" /></button>
      <button aria-label="Subir um nível" title="Subir um nível (Alt + ↑)" :disabled="!caminho" @click="subir(atual)"><Icone nome="subir" /></button>
      <Caminho ref="barraDoCaminho" :aba="atual" />
      <label class="filtro-acervo"><Icone nome="busca" :tamanho="14" /><input ref="filtro" v-model="atual.filtro" type="text" spellcheck="false" maxlength="120" aria-label="Filtrar esta pasta, ou buscar com Enter" title="Digitar filtra esta pasta. Enter busca também nas pastas de dentro." :placeholder="semPasta(caminho) ? 'Buscar no PC inteiro' : 'Filtrar ou buscar'" :disabled="!podeBuscar(caminho) && (semPasta(caminho) || (semLugar(caminho) && !atual.pasta))" @keydown="teclaDoFiltro" /><button v-if="atual.filtro" type="button" :aria-label="passo(atual).busca ? 'Sair da busca' : 'Limpar'" @click="buscar(atual, ''); atual.filtro = ''"><Icone nome="fechar" :tamanho="10" /></button></label>
    </div>
    <Ferramentas @abrir="embaixo" @windows="opcoesDoWindows" />

    <Lateral @menu="menuDoLugar" />
    <main :class="{ dividido }">
      <Painel v-for="a in mostradas" :key="dividido ? a.id : 0" :ref="(p) => guardar(a.id, p)" :aba="a" :nome="nomeDe(passo(a).caminho)" :class="{ ativo: dividido && a.id === atualId }" @lugar="menuDoLugar" @arquivo="menuDoRecente" @item="menuDaLista" />
    </main>
    <Detalhes v-if="config.acervo.painel" @espiar="espiar" />
    <footer aria-live="polite"><span>{{ recado || resumo }}</span><span>{{ livre }}</span></footer>

    <div v-if="menu" class="menu-acervo" role="menu" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"><div v-if="menu.topo.length" class="topo-do-menu"><button v-for="l in menu.topo" :key="l.nome" role="menuitem" :aria-label="l.nome" :title="l.nome" @click="menu = null; l.fazer()"><Icone :nome="l.icone" /></button></div><button v-for="l in menu.linhas" :key="l.nome" role="menuitem" :class="{ separa: l.separa }" @click="menu = null; l.fazer()"><Icone :nome="l.icone" />{{ l.nome }}</button></div>
    <Espiada v-if="espiado" ref="espiada" v-bind="espiado" @fechar="fecharEspiada" @andar="andarEspiada" @abrir="abrirEspiado"><template #pasta><div class="visto-nada"><IconeApp :id="espiado.icone" :tamanho="96" /><h3>{{ espiado.caminho.slice(espiado.caminho.lastIndexOf("\\") + 1) }}</h3><p>{{ somaEspiada === undefined ? "Somando…" : somaEspiada ? `${tamanho(somaEspiada.tam)}, ${temDentro(somaEspiada)}` : "Não deu para ler essa pasta." }}</p></div></template></Espiada>
    <Obras ref="caixas" />
  </div>
</template>

<style>
.acervo { position: absolute; inset: 0; display: grid; grid-template: 40px 44px 36px minmax(0, 1fr) 28px / 212px minmax(0, 1fr); overflow: hidden; border-radius: min(8px, var(--raio-painel)); --placa: var(--placa-cheia); font-size: var(--letra); container: acervo / inline-size }
.acervo.com-detalhes { grid-template-columns: 212px minmax(0, 1fr) 270px }
@media (max-width: 759px) { .acervo.com-detalhes { grid-template-columns: 212px minmax(0, 1fr) } .detalhes-acervo { display: none } }
.acervo.maximizada { border-radius: 0 }
.acervo.maximizada::after { display: none }
.acervo > :is(.abas-acervo, .barra-acervo, .ferramentas-acervo, footer) { grid-column: 1 / -1 }
.acervo > main { position: relative; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); min-width: 0; min-height: 0 }
.acervo > main.dividido { grid-template-columns: repeat(2, minmax(0, 1fr)) }
.acervo > main.dividido > :first-child { border-right: 1px solid var(--separador) }
.acervo > main.dividido > .ativo { box-shadow: inset 0 2px var(--ligado) }
.abas-acervo { display: flex; align-items: flex-end; min-width: 0; padding-left: 8px }
.lista-abas { display: flex; flex: 1; align-items: center; gap: 4px; min-width: 0; height: 34px; overflow: hidden }
.aba { display: flex; flex: 0 1 190px; align-items: center; gap: 8px; min-width: 44px; height: 30px; padding: 0 5px 0 10px; border-radius: calc(var(--raio-campo) - 4px); color: var(--texto-2) }
.aba:hover { background: var(--campo) }
.aba.ao-lado { background: var(--campo) }
.aba.atual { background: var(--botao); color: var(--texto) }
.aba span:not(.icone-de-app) { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.aba svg { flex: none }
.aba button { flex: none; width: 20px; height: 20px; background: none; box-shadow: none; opacity: 0 }
.aba:is(:hover, .atual) button { opacity: 1 }
.aba button:hover { background: var(--botao-foco) }
.nova-aba { flex: none; background: none; box-shadow: none }
.botoes-janela { display: flex; flex: none; align-self: flex-start; margin-left: 12px }
.botoes-janela button { width: 44px; height: 34px; border-radius: 0; background: none; box-shadow: none }
.botoes-janela button:hover { background: var(--botao-foco) }
.botoes-janela .x:hover { background: #c42b1c; color: #fff }
.barra-acervo { display: flex; align-items: center; gap: 6px; padding: 0 10px }
.barra-acervo > button { flex: none; width: 32px; height: 32px; background: none; box-shadow: none }
.barra-acervo > button:hover { background: var(--botao-foco) }
.filtro-acervo { display: flex; flex: 0 1 200px; align-items: center; gap: 8px; min-width: 90px; height: 32px; padding: 0 12px; border-radius: var(--raio-campo); background: var(--campo) }
.filtro-acervo:focus-within { box-shadow: inset 0 0 0 1.5px var(--ligado) }
.filtro-acervo svg { flex: none; opacity: 0.8 }
.filtro-acervo input { width: 100%; min-width: 0; height: 100%; padding: 0; border: 0; outline: 0; font: inherit; color: var(--texto); background: none; user-select: text }
.filtro-acervo button { flex: none; width: 20px; height: 20px; margin-right: -6px; background: none; box-shadow: none }
.filtro-acervo button:hover { background: var(--botao-foco) }
.filtro-acervo input::placeholder { color: var(--texto-2) }
.acervo > footer { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 16px; font-size: var(--letra-2); color: var(--texto-2); border-top: 1px solid var(--separador) }
.acervo > footer span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.acervo .vazio { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; height: 100%; color: var(--texto-2) }
.acervo .vazio.sobre { position: absolute; inset: 0; pointer-events: none }
.acervo .vazio.sobre button { pointer-events: auto }
.acervo .vazio button { width: auto; height: 32px; padding: 0 16px; border-radius: var(--raio-campo); color: var(--texto) }
.acervo :is(button, .aba):focus-visible { outline: 2px solid var(--ligado); outline-offset: -2px }
.menu-acervo { position: fixed; z-index: 3; width: 254px; padding: 6px; border-radius: var(--raio-campo); background: var(--menu-fundo); box-shadow: inset 0 0 0 1px var(--separador), 0 8px 24px #00000059 }
.menu-acervo button { display: flex; align-items: center; justify-content: flex-start; gap: 10px; width: 100%; height: 32px; padding: 0 10px; border-radius: calc(var(--raio-campo) - 4px); background: none; box-shadow: none }
.menu-acervo button:hover { background: var(--botao-foco) }
.menu-acervo .topo-do-menu { display: flex; gap: 2px; margin-bottom: 4px; padding-bottom: 5px; border-bottom: 1px solid var(--separador) }
.menu-acervo .topo-do-menu button { flex: 1; justify-content: center; padding: 0 }
.menu-acervo .separa { margin-top: 9px }
.menu-acervo .separa::before { content: ""; position: absolute; left: 12px; right: 12px; height: 1px; translate: 0 -21px; background: var(--separador) }
</style>
