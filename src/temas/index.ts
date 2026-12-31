// Os temas de fábrica e os da pasta da pessoa. Nenhuma tela conhece um tema pelo nome. Guia para criar um: `TEMAS.md`.
import { shallowRef } from "vue";
import { camaleaoLer, ouvir, temasLer, type Paleta } from "../ponte";
import { bases, CAMALEAO, conferirCss, deFabrica, lerFicha, type Ficha, type Tema } from "./ficha";
export type { Ficha, Tema } from "./ficha";

/** Todos os que podem ser usados agora. */
export const temas = shallowRef<Record<string, Ficha>>(deFabrica);
/** Pastas que não viraram tema, e por quê. */
export const problemas = shallowRef<{ id: string; erros: string[] }[]>([]);
export const tema = shallowRef<Tema>(bases.vidro);

const estilos = new Map<string, string>();
let atual = "vidro", mostrarTodos = false, carregados = false;

function injetar(id: string) {
  const css = estilos.get(id);
  let folha = document.head.querySelector<HTMLStyleElement>(`style[data-de="${id}"]`);
  if (css === undefined) return folha?.remove();
  if (!folha) { folha = document.createElement("style"); folha.dataset.de = id; document.head.append(folha); }
  if (folha.textContent !== css) folha.textContent = css;
}

async function carregar() {
  const novos: Record<string, Ficha> = { ...deFabrica }, ruins: typeof problemas.value = [];
  const pastas = await temasLer().catch(() => []);
  estilos.clear();
  for (const p of pastas) {
    const { ficha, erros } = lerFicha(p.ficha), todos = p.erro ? [p.erro] : [...erros, ...conferirCss(p.id, p.css)];
    if (ficha && !todos.length) { novos[p.id] = ficha; estilos.set(p.id, p.css); } else ruins.push({ id: p.id, erros: todos });
  }
  temas.value = novos; problemas.value = ruins; carregados = true;
  document.head.querySelectorAll<HTMLStyleElement>("style[data-de]").forEach((s) => { if (!estilos.has(s.dataset.de!)) s.remove(); });
}
function pintar() {
  // Tema apagado ou com defeito volta para o vidro, sem mudar a escolha da pessoa.
  const id = atual in temas.value ? atual : "vidro", t = temas.value[id];
  if (mostrarTodos) for (const outro of estilos.keys()) injetar(outro); else injetar(id);
  document.documentElement.dataset.tema = id;
  document.documentElement.dataset.base = t.base;
  tema.value = t;
}

/** As cores do papel de parede, que o Camaleão usa. */
function pintarCores(p: Paleta) { for (const [nome, cor] of Object.entries(p)) document.documentElement.style.setProperty(`--cam-${nome.replaceAll("_", "-")}`, cor); }
const buscarCores = async () => { const p = await camaleaoLer().catch(() => null); if (p) pintarCores(p); };
// Trocou o papel de parede. A ficha nova faz quem mede cor, como os ícones, medir de novo.
ouvir("camaleao", (p) => { pintarCores(p); if (atual === CAMALEAO) tema.value = { ...tema.value }; });

export async function aplicarTema(nome: string) {
  atual = nome;
  // Os de fábrica não dependem da pasta, então o painel não espera por ela.
  if (nome === CAMALEAO) await buscarCores();
  if (!(nome in deFabrica) && !(nome in temas.value)) await carregar();
  pintar();
}
/** Só para saber quais existem, sem mudar nada na tela. */
export const conhecerTemas = () => (carregados ? Promise.resolve() : carregar());
/** Para a tela de escolha, que mostra uma amostra de cada um. */
export async function carregarTodos() { mostrarTodos = true; await Promise.all([carregar(), buscarCores()]); pintar(); }

// Salvou um arquivo de tema: a tela muda na hora.
ouvir("temas", async () => { if (carregados) { await carregar(); pintar(); } });
