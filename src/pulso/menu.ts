// O menu do botão direito, e o que dá para fazer com um processo.
import { shallowRef } from "vue";
import type { NomeIcone } from "../Icone.vue";
import { pulsoFechar, pulsoMexer, pulsoMostrar } from "../ponte";
import { agoraMesmo, busca, dizer, encerrar, filhosDe, leitura, tela } from "./estado";
import type { Item } from "./Processos.vue";

export interface LinhaDoMenu { nome: string; icone: NomeIcone; fazer: () => unknown; separa?: boolean }
export const menu = shallowRef<{ x: number; y: number; linhas: LinhaDoMenu[] } | null>(null);
export function abrirMenu(e: MouseEvent, linhas: LinhaDoMenu[]) { menu.value = { x: Math.min(e.clientX, innerWidth - 262), y: Math.max(8, Math.min(e.clientY, innerHeight - linhas.length * 33 - 24)), linhas }; }

export const mexer = async (i: Item, acao: "suspender" | "prioridade" | "eficiencia", valor: string, feito = "") => {
  for (const p of i.ps) { const e = await pulsoMexer(p.pid, p.criado, acao, valor).then(() => "", String); if (e) { dizer(e); break; } if (feito) dizer(feito); }
  void agoraMesmo();
};
export async function fecharJanelas(i: Item) { const n = await pulsoFechar(i.ps.map((p) => p.pid)); dizer(n ? `Pedi para ${i.nome} fechar.` : `${i.nome} não tem janela aberta.`); }
export function menuDe(i: Item, fim: () => unknown): LinhaDoMenu[] {
  const um = i.ps.length === 1 ? i.ps[0] : null, filhos = um ? filhosDe(um, leitura.value?.processos ?? []) : [], v: LinhaDoMenu[] = [];
  if (i.ps.some((p) => p.janelas?.length)) v.push({ nome: "Fechar a janela", icone: "sair", fazer: () => fecharJanelas(i) });
  v.push({ nome: i.ps.length > 1 ? `Encerrar os ${i.ps.length}` : "Encerrar", icone: "fechar", fazer: fim });
  if (um && filhos.length) v.push({ nome: `Encerrar com os ${filhos.length} filhos`, icone: "encaixe", fazer: () => encerrar(i.nome, i.ps, filhos.length) });
  v.push(i.parado ? { nome: "Continuar", icone: "tocar", separa: true, fazer: () => mexer(i, "suspender", "nao", `${i.nome} voltou a andar.`) } : { nome: "Suspender", icone: "pausar", separa: true, fazer: () => mexer(i, "suspender", "sim", `${i.nome} está parado. Continuar traz ele de volta.`) });
  v.push({ nome: "Modo de eficiência", icone: "energia", fazer: () => mexer(i, "eficiencia", "sim", `${i.nome} agora gasta o mínimo.`) }, { nome: "Prioridade normal", icone: "subir", fazer: () => mexer(i, "eficiencia", "nao", `${i.nome} voltou ao normal.`) });
  if (i.exe) v.push({ nome: "Abrir o local do arquivo", icone: "pasta", separa: true, fazer: () => pulsoMostrar(i.exe).catch(dizer) }, { nome: "Copiar o caminho", icone: "copiar", fazer: () => navigator.clipboard.writeText(i.exe).then(() => dizer("Caminho copiado."), dizer) });
  v.push({ nome: "Ver as conexões dele", icone: "globo", separa: !i.exe, fazer: () => { busca.value = um ? String(um.pid) : i.nome; tela.value = "conexoes"; } });
  return v;
}
