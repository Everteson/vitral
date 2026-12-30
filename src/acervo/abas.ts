// As abas de uma janela: onde cada uma está, por onde passou, o que mostra e o que está marcado.
import { computed, markRaw, reactive, ref, watch } from "vue";
import { config } from "../config";
import { acervoAchados, acervoBuscar, acervoExecutar, acervoLembrar, acervoLer, acervoOlhar, acervoPararBusca, acervoResolver, acervoVisitou, ouvir } from "../ponte";
import { eCaixa, juntar, partir, Pasta, simples } from "./pasta";
import { comSenha } from "./senha";

export type Ordem = "nome" | "data" | "tipo" | "tamanho";
/** Crua: o Vue não vigia cada número dela, que podem ser centenas de milhares. */
type PastaCrua = ReturnType<typeof markRaw<Pasta>>;
/** `busca` é o que se procura nas pastas de dentro, e `id` o número dela no Rust: voltar para uma busca mostra de novo sem procurar de novo. */
interface Passo { caminho: string; rolagem: number; foco: string | null; busca?: string; id?: number }
interface Jeito { ordem: Ordem; desce: boolean; vista: "lista" | "grade" }
export interface Aba extends Jeito {
  id: number; passos: Passo[]; onde: number;
  pasta: PastaCrua | null; erro: string; lendo: boolean;
  filtro: string; /** Posições depois do filtro. Nulo é tudo. */ filtrados: Uint32Array | null;
  marcados: Set<number>; foco: number; ancora: number;
  /** Muda quando a lista precisa ir até o item com foco, ou voltar à rolagem guardada. */
  rolarPara: { foco: boolean; vez: number };
}

export const abas = reactive<Aba[]>([]), atualId = ref(0);
export const atual = computed(() => abas.find((a) => a.id === atualId.value) as Aba);
export const passo = (a: Aba) => a.passos[a.onde];
/** Duas telas não são pasta: o Início, que é o caminho vazio, e Este PC. A Lixeira e a Rede têm lista, mas não recebem arquivo novo. */
export const PC = "pc:", LIXEIRA = "lixeira:", REDE = "rede:";
export const eComputador = (c: string) => /^\\\\[^\\?.][^\\]*\\?$/.test(c);
/** Tem lista, mas não é uma pasta onde se possa pôr coisas. */
export const semLugar = (c: string) => semPasta(c) || c === LIXEIRA || c === REDE || eComputador(c);
export const semPasta = (c: string) => !c || c === PC;
export const recado = ref("");
let apagar = 0;
export function dizer(t: unknown) { recado.value = String(t); clearTimeout(apagar); apagar = window.setTimeout(() => (recado.value = ""), 5000); }

// ---------- o jeito de cada pasta ----------
const GUARDADOS = "acervo-jeitos", MAXIMO = 300;
const jeitos = (): Record<string, Jeito> => { try { return JSON.parse(localStorage.getItem(GUARDADOS) ?? "{}"); } catch { return {}; } };
const jeitoDe = (c: string): Jeito => jeitos()[c.toLowerCase()] ?? { ordem: "nome", desce: false, vista: config.value.acervo.vista };
export function mudarJeito(a: Aba, j: Partial<Jeito>) {
  const reler = (j.ordem ?? a.ordem) !== a.ordem || (j.desce ?? a.desce) !== a.desce;
  Object.assign(a, j);
  const todos = jeitos(), chave = passo(a).caminho.toLowerCase();
  delete todos[chave]; todos[chave] = { ordem: a.ordem, desce: a.desce, vista: a.vista };
  const nomes = Object.keys(todos); for (const n of nomes.slice(0, Math.max(0, nomes.length - MAXIMO))) delete todos[n];
  localStorage.setItem(GUARDADOS, JSON.stringify(todos));
  if (reler) void ler(a, true); else a.rolarPara = { foco: true, vez: a.rolarPara.vez + 1 };
}
/** Clicar de novo na mesma coluna inverte. Data e tamanho começam pelos maiores, que é o que se procura. */
export const ordenarPor = (a: Aba, ordem: Ordem) => mudarJeito(a, { ordem, desce: a.ordem === ordem ? !a.desce : ordem === "data" || ordem === "tamanho" });

// ---------- ler ----------
const olhadas = () => [...new Set(mostradas.value.filter(Boolean).map((a) => passo(a).caminho).filter((c) => !semLugar(c)))];
const pedidos = new Map<number, number>();
let conta = 0;
/** `manter` é a mesma pasta de novo: o que estava marcado continua, mesmo que tenha mudado de lugar. `marcarEstes` são os que acabaram de chegar. */
export async function ler(a: Aba, manter = false, marcarEstes?: string[]) {
  const vez = ++conta, p = passo(a), eraPasta = a.pasta;
  pedidos.set(a.id, vez);
  const minha = () => pedidos.get(a.id) === vez;
  const nomes = marcarEstes ? new Set(marcarEstes) : manter && eraPasta ? new Set([...a.marcados].slice(0, 20000).map((i) => eraPasta.nome(i))) : new Set<string>();
  const foco = marcarEstes ? marcarEstes[0] : manter && eraPasta && a.foco >= 0 && a.foco < eraPasta.n ? eraPasta.nome(a.foco) : p.foco;
  if (!manter) { a.marcados = markRaw(new Set()); a.foco = a.ancora = -1; a.erro = ""; }
  if (semPasta(p.caminho) && !p.busca) { a.pasta = null; a.lendo = false; a.erro = ""; return; }
  // Pasta rápida troca direto. Só disco lento ou rede deixa a lista anterior sair antes.
  const demora = window.setTimeout(() => { if (minha()) { a.lendo = true; if (!manter) a.pasta = null; } }, 180);
  try {
    const nova = p.busca ? await procurar(a, p, minha, manter) : markRaw(new Pasta(await comSenha(p.caminho, () => acervoLer(p.caminho, a.ordem, a.desce))));
    if (!nova || !minha()) return;
    // Numa busca a pessoa pode ter marcado algo enquanto o resto aparecia.
    const meio = p.busca && !marcarEstes && a.pasta?.achados ? a.pasta : null;
    a.pasta = nova; a.erro = "";
    // Pasta apagada e criada de novo tem outro vigia. Pedir de novo o mesmo não custa nada.
    if (mostradas.value.includes(a)) void acervoOlhar(olhadas());
    a.marcados = markRaw(nova.achar(meio ? new Set([...a.marcados].map((i) => meio.nome(i))) : nomes));
    filtrar(a);
    const este = meio ? (a.foco >= 0 ? meio.nome(a.foco) : null) : foco;
    a.foco = este ? ([...nova.achar(new Set([este]))][0] ?? -1) : -1;
    if (!manter && !meio && a.foco >= 0) a.marcados = markRaw(new Set([a.foco]));
    a.ancora = a.foco;
    if ((!manter && !meio) || marcarEstes) a.rolarPara = { foco: a.foco >= 0 && (!!marcarEstes || !p.rolagem), vez: a.rolarPara.vez + 1 };
  } catch (e) { if (minha()) { a.pasta = null; a.erro = String(e); a.marcados = markRaw(new Set()); } }
  finally { clearTimeout(demora); if (minha()) a.lendo = false; }
}
/** Devolve o resultado final. Enquanto procura, o que já apareceu vai para a tela, com as marcas no lugar. */
async function procurar(a: Aba, p: Passo, minha: () => boolean, manter: boolean): Promise<PastaCrua | null> {
  // Já tinha uma lista: ela fica até a nova estar completa, para não encolher na cara da pessoa.
  const calada = manter && !!a.pasta?.achados;
  for (let vez = 0; ; vez++) {
    p.id ??= await acervoBuscar(semPasta(p.caminho) ? "" : p.caminho, p.busca!);
    let b: ArrayBuffer;
    try { b = await acervoAchados(p.id, a.ordem, a.desce, true); } catch (e) { if (String(e) !== "ACABOU" || vez > 0) throw e; p.id = undefined; continue; }
    if (!minha()) return null;
    const nova = markRaw(new Pasta(b)), velha = a.pasta;
    if (!nova.procurando) return nova;
    if (!calada && nova.n !== (velha?.achados ? velha.n : -1)) {
      const marcados = velha?.achados ? new Set([...a.marcados].map((i) => velha.nome(i))) : new Set<string>(), foco = velha?.achados && a.foco >= 0 ? velha.nome(a.foco) : null;
      a.pasta = nova; a.marcados = markRaw(nova.achar(marcados)); a.foco = a.ancora = foco ? ([...nova.achar(new Set([foco]))][0] ?? -1) : -1; filtrar(a);
    }
    a.lendo = true;
    await new Promise((r) => setTimeout(r, 300));
    if (!minha()) return null;
  }
}
/** No Início e em Este PC a busca é no PC inteiro, se a lista dele estiver ligada. */
export const podeBuscar = (c: string) => !semLugar(c) || (semPasta(c) && config.value.indice.ligado);
/** Vazio volta para a pasta. */
export function buscar(a: Aba, texto: string) {
  const p = passo(a), t = texto.trim();
  // Na Lixeira e na Rede o filtro já vê tudo.
  if (semLugar(p.caminho) && !podeBuscar(p.caminho)) return;
  guardarFoco(a);
  if (p.busca) { if (!t) { const antes = a.passos[a.onde - 1]; return antes && !antes.busca && antes.caminho === p.caminho ? voltar(a, -1) : void ir(a, p.caminho); } a.passos.splice(a.onde + 1); Object.assign(p, { busca: t, id: undefined, rolagem: 0, foco: null }); }
  else if (t) { a.passos.splice(a.onde + 1); a.passos.push({ caminho: p.caminho, rolagem: 0, foco: null, busca: t }); a.onde = a.passos.length - 1; }
  else return;
  void chegar(a);
}
/** O que já apareceu fica. */
export const pararBusca = () => acervoPararBusca();
export function filtrar(a: Aba) {
  const t = simples(a.filtro.trim()), p = a.pasta;
  // Numa busca o texto já foi usado, e o Rust entende mais coisa do que este filtro.
  if (!t || !p || p.achados) { a.filtrados = null; return; }
  const v: number[] = [];
  for (let i = 0; i < p.n; i++) if (simples(p.lixeira ? partir(p.nome(i))[1] : p.nome(i)).includes(t)) v.push(i);
  a.filtrados = markRaw(Uint32Array.from(v));
  // O que o filtro esconde deixa de estar marcado: ninguém pode mexer, sem querer, no que não está vendo.
  if (a.marcados.size) { const s = new Set<number>(); for (const i of v) if (a.marcados.has(i)) s.add(i); a.marcados = markRaw(s); }
}
export const quantos = (a: Aba) => a.filtrados?.length ?? a.pasta?.n ?? 0;
/** F5. Numa busca, procura de novo. */
export function reler(a: Aba) { passo(a).id = undefined; return ler(a, true); }
/** Da posição na tela para o item da pasta. */
export const itemEm = (a: Aba, pos: number) => (a.filtrados ? a.filtrados[pos] : pos);
export function posicaoDe(a: Aba, item: number) {
  const f = a.filtrados;
  if (!f) return item;
  let e = 0, d = f.length - 1;
  while (e <= d) { const m = (e + d) >> 1; if (f[m] === item) return m; if (f[m] < item) e = m + 1; else d = m - 1; }
  return -1;
}

// ---------- andar ----------
function guardarFoco(a: Aba) { const p = a.pasta; if (p && a.foco >= 0 && a.foco < p.n) passo(a).foco = p.nome(a.foco); }
export function ir(a: Aba, caminho: string, marcar: string | null = null) {
  guardarFoco(a);
  if (passo(a).caminho === caminho && !marcar && !passo(a).busca) return ler(a, true);
  a.passos.splice(a.onde + 1); a.passos.push({ caminho, rolagem: 0, foco: marcar }); a.onde = a.passos.length - 1;
  return chegar(a);
}
function chegar(a: Aba) { if (a.pasta?.procurando) void acervoPararBusca(); a.filtro = passo(a).busca ?? ""; a.filtrados = null; Object.assign(a, jeitoDe(passo(a).caminho)); return ler(a); }
export function voltar(a: Aba, quanto: number) { const p = a.onde + quanto; if (p < 0 || p >= a.passos.length) return; guardarFoco(a); a.onde = p; void chegar(a); }
export function paiDe(c: string): string | null {
  if (!c) return null;
  if (c === PC || c === LIXEIRA || c === REDE) return "";
  if (eComputador(c)) return REDE;
  if (/^[a-z]:\\?$/i.test(c)) return PC;
  const corte = c.lastIndexOf("\\"), pai = c.slice(0, corte);
  return /^[a-z]:$/i.test(pai) ? `${pai}\\` : pai;
}
/** Sobe um nível, com a pasta de onde veio marcada. */
export function subir(a: Aba) { if (passo(a).busca) return void buscar(a, ""); const c = passo(a).caminho, pai = paiDe(c); if (pai !== null) void ir(a, pai, !semPasta(pai) ? c.slice(c.lastIndexOf("\\") + 1) : null); }
export async function digitar(a: Aba, texto: string) { const r = await acervoResolver(texto, passo(a).caminho); await ir(a, r.caminho, r.marcar); }

let proxima = 1;
export function novaAba(caminho = "", marcar: string | null = null, ficar = true, noFim = false) {
  const a = reactive<Aba>({ id: proxima++, passos: [{ caminho, rolagem: 0, foco: marcar }], onde: 0, ...jeitoDe(caminho), pasta: null, erro: "", lendo: false, filtro: "", filtrados: null, marcados: markRaw(new Set()), foco: -1, ancora: -1, rolarPara: { foco: false, vez: 0 } });
  const aqui = abas.findIndex((b) => b.id === atualId.value);
  abas.splice(aqui < 0 || noFim ? abas.length : aqui + 1, 0, a);
  if (ficar || !atualId.value) atualId.value = a.id;
  return ler(abas.find((b) => b.id === a.id)!);
}
/** Volta de uma queda, com as mesmas pastas na mesma ordem. */
export async function restaurar(caminhos: string[], frente: number) {
  const lendo = caminhos.map((c) => novaAba(c, null, false, true));
  atualId.value = abas[Math.min(frente, abas.length - 1)].id;
  await Promise.all(lendo);
}
/** Diz se ainda sobrou alguma. */
export function fecharAba(id: number) {
  const i = abas.findIndex((a) => a.id === id);
  if (i < 0) return true;
  if (abas.length === 1) return false;
  if (dividido.value?.includes(id)) dividido.value = null;
  abas.splice(i, 1); pedidos.delete(id);
  if (atualId.value === id) atualId.value = abas[Math.min(i, abas.length - 1)].id;
  return true;
}
export const trocarAba = (quanto: number) => { const i = abas.findIndex((a) => a.id === atualId.value); atualId.value = abas[(i + quanto + abas.length) % abas.length].id; };

// ---------- dois painéis ----------
/** As duas abas que estão na tela, a da esquerda e a da direita. A outra fica à vista, mas quem recebe o teclado é a atual. */
export const dividido = ref<[number, number] | null>(null);
export const mostradas = computed(() => (dividido.value ? dividido.value.map((id) => abas.find((a) => a.id === id)!).filter(Boolean) : [atual.value]));
export async function dividir() {
  if (dividido.value) { dividido.value = null; return; }
  const aqui = atual.value, vizinha = () => abas[abas.indexOf(aqui) + 1];
  // Sem outra aba à direita, abre a mesma pasta de novo: dali a pessoa vai para onde quer.
  if (!vizinha()) await novaAba(passo(aqui).caminho, null, false);
  dividido.value = [aqui.id, vizinha().id];
}
export const outroLado = () => { const d = dividido.value; if (d) atualId.value = d[0] === atualId.value ? d[1] : d[0]; };
// Escolher outra aba troca a do lado em que a pessoa estava.
watch(atualId, (n, o) => { const d = dividido.value; if (d && !d.includes(n)) dividido.value = d[0] === o ? [n, d[1]] : [d[0], n]; }, { flush: "sync" });

// ---------- abrir ----------
export function caminhoDe(a: Aba, i: number) { const nome = a.pasta!.nome(i), c = passo(a).caminho; return a.pasta!.lixeira ? nome.slice(nome.indexOf("\0") + 1) : c === REDE ? `\\\\${nome}` : juntar(semPasta(c) ? "" : c, nome); }
export async function abrirItens(a: Aba, itens: number[]) {
  const p = a.pasta;
  if (!p || !itens.length) return;
  if (p.lixeira) return dizer("Restaure antes de abrir. Espaço mostra o que é.");
  // Um compactado dentro de outro sai antes para uma pasta temporária, e quem diz onde é o Rust.
  const entra = (i: number) => p.ePasta(i) || (!p.leitura && eCaixa(p.nome(i)));
  if (itens.length === 1 && entra(itens[0])) return void ir(a, caminhoDe(a, itens[0]));
  // Enter com muita coisa marcada quase sempre é engano.
  if (itens.length > 15) return dizer(`São ${itens.length} itens. Abro no máximo 15 de uma vez.`);
  const caminhos = itens.map((i) => ({ c: caminhoDe(a, i), pasta: entra(i) }));
  for (const { c, pasta } of caminhos) {
    if (pasta) { void novaAba(c, null, false); continue; }
    const destino = await comSenha(c, () => acervoExecutar("abrir", c)).catch((e) => { dizer(e); return null; });
    if (destino) { if (itens.length === 1) await ir(a, destino); else void novaAba(destino, null, false); }
  }
}

// ---------- a pasta mudou por fora ----------
/** Só o que está na tela é olhado; as outras abas são relidas quando voltam. */
export function acompanhar() {
  let visita = 0;
  const velhas = new Set<number>();
  watch(() => atual.value && [atual.value.id, passo(atual.value).caminho] as const, (n, o) => {
    // Voltar para uma busca não procura tudo de novo: para isso tem o F5.
    if (o && n && o[0] !== n[0] && !dividido.value?.includes(o[0]) && !passo(abas.find((a) => a.id === o[0]) ?? atual.value).busca) velhas.add(o[0]);
    // Ficou um tempo aqui: conta para as pastas frequentes. Só passar por dentro não conta.
    clearTimeout(visita); if (n && !semLugar(n[1])) visita = window.setTimeout(() => void acervoVisitou(n[1]), 2500);
    if (n && velhas.delete(n[0])) void ler(atual.value, true);
  }, { immediate: true });
  watch(() => olhadas().join("\n"), () => void acervoOlhar(olhadas()), { immediate: true });
  watch(() => [abas.map((a) => passo(a).caminho), abas.findIndex((a) => a.id === atualId.value)] as const, ([c, i]) => void acervoLembrar(c, i), { immediate: true });
  ouvir("pasta-mudou", (c) => { for (const a of mostradas.value) if (a && passo(a).caminho === c && !passo(a).busca) void ler(a, true); });
  // Fechar a aba ou trocar de lugar no meio de uma busca.
  addEventListener("beforeunload", () => void acervoPararBusca());
  watch(() => [config.value.acervo.ocultos], () => { for (const a of abas) void reler(a); });
}
