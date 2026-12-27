// Os temas de fábrica e os da pasta da pessoa. Nenhuma tela conhece um tema pelo nome. Guia para criar um: `TEMAS.md`.
import { shallowRef } from "vue";
import { ouvir, temasLer } from "../ponte";
import { bases, conferirCss, lerFicha, type Ficha, type Tema } from "./ficha";
export type { Ficha, Tema } from "./ficha";

/** Todos os que podem ser usados agora. */
export const temas = shallowRef<Record<string, Ficha>>(bases);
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
  const novos: Record<string, Ficha> = { ...bases }, ruins: typeof problemas.value = [];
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

export async function aplicarTema(nome: string) {
  atual = nome;
  // Os de fábrica não dependem da pasta, então o painel não espera por ela.
  if (!(nome in bases) && !(nome in temas.value)) await carregar();
  pintar();
}
/** Para a tela de escolha, que mostra uma amostra de cada um. */
export async function carregarTodos() { mostrarTodos = true; await carregar(); pintar(); }

// Salvou um arquivo de tema: a tela muda na hora.
ouvir("temas", async () => { if (carregados) { await carregar(); pintar(); } });
