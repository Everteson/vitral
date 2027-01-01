import { ref } from "vue";
import { agendasEventos, agendasOlhar, notaApagar, notaCriar, notasLer, ouvir, type Nota } from "../ponte";
import { chave, type Evento } from "./itens";

export * from "./itens";
export const notas = ref<Nota[]>([]), eventos = ref<Evento[]>([]);
export const carregar = async () => { [notas.value, eventos.value] = await Promise.all([notasLer(), agendasEventos().catch(() => [])]); };
/** Para a janela que fica aberta: o que mudar em outra chega aqui. */
export function seguir() { ouvir("notas", (v) => (notas.value = v)); ouvir("eventos", (v) => (eventos.value = v)); }
/** Ao abrir um painel, pergunta se há evento novo. Quem manda na pressa é o Rust. */
export const olhar = () => void agendasOlhar(false);
export const criar = async (dia: string, hora: string, texto: string) => { notas.value = await notaCriar(dia, hora, texto); };
export const apagar = async (id: number) => { notas.value = await notaApagar(id); };

/** Aceita 9, 930, 9:30, 9h30. Vazio é o dia todo; o que não for hora volta nulo. */
export function lerHora(t: string) {
  const s = t.trim().toLowerCase();
  if (!s) return "";
  const p = /^(\d{1,2})(?:[:h]?(\d{2}))?h?$/.exec(s);
  return p && +p[1] < 24 && +(p[2] ?? 0) < 60 ? `${p[1].padStart(2, "0")}:${p[2] ?? "00"}` : null;
}

const semana = ["dom", "seg", "ter", "qua", "qui", "sex", "sab"];
/** Aceita hoje, amanhã, sexta, 28, 28/12 e 28/12/2027. Vazio é hoje. Sem mês ou ano, vale o próximo que ainda vem. */
export function lerDia(t: string, agora = new Date()): string | null {
  const s = t.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  const hoje = new Date(agora.getFullYear(), agora.getMonth(), agora.getDate());
  const mais = (n: number) => chave(new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() + n));
  if (!s || s === "hoje") return mais(0);
  if (s === "amanha") return mais(1);
  const w = s.length >= 3 ? semana.findIndex((d) => s.startsWith(d)) : -1;
  if (w >= 0) return mais((w - hoje.getDay() + 7) % 7 || 7);
  const p = /^(\d{1,2})(?:[/.-](\d{1,2})(?:[/.-](\d{2}|\d{4}))?)?$/.exec(s);
  if (!p) return null;
  const dia = +p[1], ano = p[3] ? (+p[3] < 100 ? 2000 + +p[3] : +p[3]) : hoje.getFullYear();
  const montar = (a: number, m: number) => { const d = new Date(a, m, dia); return d.getDate() === dia && d.getMonth() === ((m % 12) + 12) % 12 ? d : null; };
  if (p[2]) {
    const m = +p[2] - 1;
    if (m < 0 || m > 11) return null;
    const d = montar(ano, m), certo = d && !p[3] && d < hoje ? montar(ano + 1, m) : d;
    return certo && chave(certo);
  }
  // Dia 31 em mês curto pula para o próximo mês que tem.
  for (let m = hoje.getMonth(); m < hoje.getMonth() + 3; m++) { const d = montar(ano, m); if (d && d >= hoje) return chave(d); }
  return null;
}
export const maiuscula = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
