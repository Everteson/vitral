// O que muda arquivos, do lado da tela: copiar, colar, apagar, renomear, desfazer e arrastar. Quem faz é o Rust (`acervo/mexer.rs`).
import { ref, shallowRef } from "vue";
import { config } from "../config";
import { acervoAlvo, acervoApagar, acervoArrastar, acervoColar, acervoCompactar, acervoCopiar, acervoDesfazer, acervoExtrair, acervoLixeira, acervoNovo, acervoRenomear, acervoSoltar, ouvir, type Arrasto, type FimDaObra, type Obra, type PerguntaDaObra } from "../ponte";
import { abas, atual, atualId, caminhoDe, dizer, ler, LIXEIRA, passo, reler, semLugar, semPasta, type Aba } from "./abas";
import { abertos, lerLugares } from "./lugares";
import { finalDe, inteiro, partir } from "./pasta";
import { comSenha } from "./senha";

export const obras = ref<Obra[]>([]), pergunta = ref<PerguntaDaObra | null>(null), falhou = ref<FimDaObra | null>(null);
export const confirmar = shallowRef<{ titulo: string; texto: string; botao: string; fazer: () => unknown; nao?: () => unknown } | null>(null);
/** Os que estão recortados ficam apagados na lista. */
export const recortados = ref(new Set<string>());
/** Muda quando alguma pasta pode ter mudado: a árvore da lateral relê o que está aberto. */
export const versao = ref(0);
export const ondeMexer = () => { const c = passo(atual.value).caminho; return semLugar(c) || atual.value.pasta?.leitura || passo(atual.value).busca ? null : c; };
export const marcados = (a: Aba = atual.value) => (a.pasta ? [...a.marcados].sort((x, y) => x - y).map((i) => caminhoDe(a, i)) : []);
const nomeDe = (c: string) => c.slice(c.lastIndexOf("\\") + 1);
const itens = (n: number) => `${inteiro(n)} ${n === 1 ? "item" : "itens"}`;

// ---------- copiar, colar, apagar ----------
export function copiar(recortar: boolean, v = marcados()) {
  if (!v.length) return;
  if (atual.value.pasta?.lixeira) return dizer(ANTES);
  // Do compactado sai uma cópia, que pode demorar.
  if (atual.value.pasta?.leitura) { recortar = false; dizer("Tirando do compactado…"); }
  void comSenha(v[0], () => acervoCopiar(v, recortar)).then(() => dizer(`${itens(v.length)} ${recortar ? "para mover" : "para copiar"}. Cole com Ctrl + V.`), dizer);
}
export function colar(destino = ondeMexer(), atalho = false) { if (destino) void acervoColar(destino, atalho).catch(dizer); }
const ANTES = "Restaure antes de usar.";
export const restaurar = () => { const v = marcados(); if (v.length) void acervoLixeira("voltar", v).catch(dizer); };
export const esvaziar = () => { confirmar.value = { titulo: "Esvaziar a Lixeira?", texto: "Tudo que está nela some de vez, de todos os discos, e não tem como desfazer.", botao: "Esvaziar", fazer: () => acervoLixeira("esvaziar").catch(dizer) }; };
export function apagar(deVez: boolean, v = marcados()) {
  if (!v.length) return;
  if (atual.value.pasta?.lixeira) { const n = partir(atual.value.pasta.nome([...atual.value.marcados][0]))[1]; confirmar.value = { titulo: v.length === 1 ? `Apagar "${n}" de vez?` : `Apagar ${itens(v.length)} de vez?`, texto: "Já está na Lixeira, então não tem como desfazer.", botao: "Apagar", fazer: () => acervoLixeira("apagar", v).catch(dizer) }; return; }
  if (!deVez) return void acervoApagar(v, false).catch(dizer);
  confirmar.value = { titulo: v.length === 1 ? `Apagar "${nomeDe(v[0])}" de vez?` : `Apagar ${itens(v.length)} de vez?`, texto: "Não vai para a Lixeira e não tem como desfazer.", botao: "Apagar", fazer: () => acervoApagar(v, true).catch(dizer) };
}
export const desfazer = (refazer: boolean) => void acervoDesfazer(refazer).catch(dizer);

// ---------- compactados ----------
/** Os marcados de dentro, ou tudo. Fora de um compactado, são os próprios compactados marcados. Vão para o lado dele. */
export function extrair() {
  const a = atual.value, v = marcados(a);
  for (const [c, quais] of a.pasta?.leitura ? [[passo(a).caminho, v] as const] : v.map((c) => [c, []] as const)) void comSenha(c, () => acervoExtrair(c, [...quais])).catch(dizer);
}
export const compactar = (sete: boolean) => { const v = marcados(); if (v.length) void acervoCompactar(v, sete).catch(dizer); };

// ---------- nomes ----------
export const renomeando = ref<{ aba: number; nome: string } | null>(null);
export function comecarNome() { const a = atual.value; if (a.pasta?.lixeira) return dizer(ANTES); if (passo(a).caminho && semLugar(passo(a).caminho)) return; if (a.pasta?.leitura) return dizer("Dentro de um compactado não dá para mexer. Extraia antes."); if (a.pasta && a.marcados.size) { const i = a.marcados.has(a.foco) ? a.foco : [...a.marcados][0]; renomeando.value = { aba: a.id, nome: a.pasta.nome(i) }; } }
/** O nome sem o final, que é o que quase sempre se quer trocar. */
export const semFinal = (nome: string, pasta: boolean) => (pasta ? nome : nome.slice(0, nome.length - finalDe(nome).length));
export async function acabarNome(novo: string | null, pasta: boolean) {
  const r = renomeando.value, a = abas.find((b) => b.id === r?.aba);
  renomeando.value = null;
  if (!r || !a?.pasta || novo === null) return;
  const [onde, era] = partir(r.nome), final = pasta ? "" : finalDe(era), nome = config.value.acervo.finais || pasta ? novo.trim() : novo.trim() + era.slice(era.length - final.length), v = marcados(a);
  if (!nome || (nome === era && v.length === 1)) return;
  const fazer = async () => {
    try { const novos = await acervoRenomear(v.length ? v : [caminhoDe(a, [...a.pasta!.achar(new Set([r.nome]))][0])], nome); mudou(); const busca = !!passo(a).busca; if (busca) passo(a).id = undefined; await ler(a, true, novos.map((n) => (busca && onde ? `${onde}\\${nomeDe(n)}` : nomeDe(n)))); }
    catch (e) { dizer(e); void ler(a, true); }
  };
  if (final && v.length === 1 && finalDe(nome) !== final) confirmar.value = { titulo: `Trocar o final de ${final} para ${finalDe(nome) || "nenhum"}?`, texto: "O arquivo pode parar de abrir no programa certo.", botao: "Trocar", fazer };
  else await fazer();
}
export async function novo(tipo: "pasta" | "texto") {
  const onde = ondeMexer(), a = atual.value;
  if (!onde) return;
  try { const nome = nomeDe(await acervoNovo(onde, tipo)); mudou(); a.filtro = ""; await ler(a, true, [nome]); renomeando.value = { aba: a.id, nome }; } catch (e) { dizer(e); }
}
function mudou() { versao.value++; }

// ---------- arrastar ----------
/** `sobre` é a pasta que receberia agora. `levando` são os nossos, quando o arrasto saiu desta janela. */
export const sobre = ref<string | null>(null), levando = ref(new Set<string>());
export const soltarMenu = shallowRef<{ x: number; y: number; destino: string } | null>(null);
export async function arrastar(v: string[]) {
  if (levando.value.size || !v.length || semLugar(passo(atual.value).caminho)) return;
  levando.value = new Set(v);
  try { await comSenha(v[0], () => acervoArrastar(v)); } catch (e) { dizer(e); } finally { levando.value = new Set(); largar(); }
}
let espera = 0, esperando = "";
function largar() { sobre.value = null; clearTimeout(espera); esperando = ""; }
/** Parar em cima de uma aba traz ela para a frente; de um ramo fechado, abre. */
function demorar(el: Element | null) {
  const aba = el?.closest<HTMLElement>("[data-aba]")?.dataset.aba, ramo = el?.closest<HTMLElement>("[data-ramo]")?.dataset.ramo, quem = aba ? `aba:${aba}` : ramo ? `ramo:${ramo}` : "";
  if (quem === esperando) return;
  clearTimeout(espera); esperando = quem;
  if (quem) espera = window.setTimeout(() => { if (aba) atualId.value = +aba; else if (ramo) abertos.add(ramo); }, 700);
}
const verbos: Record<string, string> = { mover: "Mover", copiar: "Copiar", atalho: "Criar atalho de" };
function arrasto(a: Arrasto) {
  if (a.fase === "sai") return largar();
  const x = a.x / devicePixelRatio, y = a.y / devicePixelRatio, el = document.elementFromPoint(x, y), c = el?.closest<HTMLElement>("[data-solta]")?.dataset.solta ?? null;
  const alvo = c && !semPasta(c) && !levando.value.has(c) ? c : null;
  if (a.fase === "solta") {
    const destino = sobre.value;
    largar();
    if (!destino) return;
    if (a.direito) soltarMenu.value = { x, y, destino }; else void acervoSoltar(a.acao, destino).catch(dizer);
    return;
  }
  demorar(el);
  if (alvo !== sobre.value || a.fase === "entra") { sobre.value = alvo; void acervoAlvo(alvo); }
  if (alvo && a.acao) dizer(`${verbos[a.acao]} ${itens(a.quantos)} ${a.acao === "atalho" ? "em" : "para"} ${alvo === LIXEIRA ? "a Lixeira" : nomeDe(alvo) || alvo}`);
}

// ---------- o que volta do Rust ----------
const feito: Record<string, [string, string]> = { copiar: ["copiado", "copiados"], mover: ["movido", "movidos"], lixeira: ["foi para a Lixeira", "foram para a Lixeira"], apagar: ["apagado", "apagados"], atalho: ["atalho criado", "atalhos criados"], extrair: ["extraído", "extraídos"], compactar: ["compactado", "compactados"], voltar: ["voltou para onde estava", "voltaram para onde estavam"] };
function acabou(f: FimDaObra) {
  if (pergunta.value?.id === f.id) pergunta.value = null;
  mudou(); void lerLugares();
  // Seleciona o que chegou, em quem está olhando essa pasta.
  if (f.novos.length) for (const a of abas) if (!passo(a).busca && passo(a).caminho.toLowerCase() === f.destino.toLowerCase()) void ler(a, true, f.novos.map(nomeDe));
  // Numa busca ninguém avisa que os arquivos mudaram.
  if (atual.value && passo(atual.value).busca && !["copiar", "extrair", "compactar"].includes(f.acao)) void reler(atual.value);
  for (const a of abas) if (passo(a).caminho === LIXEIRA) void ler(a, true);
  if (f.acao === "esvaziar" && !f.quantasFalhas) return dizer("A Lixeira está vazia.");
  if (f.quantasFalhas) { falhou.value = f; return; }
  if (f.cancelada) return dizer(f.feitos ? `Cancelado. ${itens(f.feitos)} já tinham ido.` : "Cancelado. Nada foi feito.");
  if (f.acao === "desfazer" || f.acao === "refazer") return dizer(f.acao === "desfazer" ? "Desfeito. Ctrl + Y faz de novo." : "Refeito.");
  const t = feito[f.acao], n = f.feitos;
  if (n && t) dizer(`${f.acao === "atalho" ? `${n} ${t[n === 1 ? 0 : 1]}` : `${itens(n)} ${t[n === 1 ? 0 : 1]}`}.${f.pulados ? ` ${itens(f.pulados)} sem mexer.` : ""}${f.desfaz ? " Ctrl + Z desfaz." : ""}`);
  else if (f.pulados) dizer("Nada mudou.");
  if (f.acao === "extrair" && n && !abas.some((a) => passo(a).caminho.toLowerCase() === f.destino.toLowerCase())) dizer(`${itens(n)} ${t[n === 1 ? 0 : 1]} em ${nomeDe(f.destino) || f.destino}.`);
}
export function cuidarDasTarefas() {
  ouvir("obras", (o) => (obras.value = o)); ouvir("obra-pergunta", (p) => (pergunta.value = p)); ouvir("obra-fim", acabou);
  ouvir("prancheta", (v) => (recortados.value = new Set(v))); ouvir("arrasto", arrasto); ouvir("disco", (e) => { if (e) dizer(e); else dizer("Pode tirar o disco."); void lerLugares(); });
}
