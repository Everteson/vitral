import { ref } from "vue";
import { notaApagar, notaCriar, notasLer, type Nota } from "../ponte";

export const notas = ref<Nota[]>([]);
export const carregar = async () => { notas.value = await notasLer(); };
export const criar = async (dia: string, hora: string, texto: string) => { notas.value = await notaCriar(dia, hora, texto); };
export const apagar = async (id: number) => { notas.value = await notaApagar(id); };

/** Data local em AAAA-MM-DD. O toISOString daria o dia de Londres. */
export const chave = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
export const deChave = (c: string) => { const [a, m, d] = c.split("-").map(Number); return new Date(a, m - 1, d); };
/** "Hoje", "Amanhã", "sexta, 1 jan". */
export function nomeDoDia(dia: string) {
  const d = deChave(dia), longe = Math.round((d.getTime() - deChave(chave(new Date())).getTime()) / 86400000);
  if (longe === 0) return "Hoje";
  if (longe === 1) return "Amanhã";
  if (longe === -1) return "Ontem";
  return `${d.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", "")}, ${d.toLocaleDateString("pt-BR", { day: "numeric", month: "short" }).replace(".", "").replace(" de ", " ")}`;
}
/** "Hoje, 14:00", "Amanhã", "4 jan, 09:30". */
export function quando(n: Nota) {
  const nome = nomeDoDia(n.dia), curto = nome.includes(",") ? nome.split(", ")[1] : nome;
  return [curto, n.hora].filter(Boolean).join(", ");
}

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
