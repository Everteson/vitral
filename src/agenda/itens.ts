// Junta as notas com os eventos das agendas de fora. Só contas, sem tela nem Windows: quem confere é `npm run agenda`.

export interface NotaLida { id: number; dia: string; hora: string; texto: string }
/** Hora vazia é o dia todo. `ateDia` é o último dia em que ele acontece, e `ateHora` "24:00" é até a meia-noite. */
export interface Evento { dia: string; hora: string; ateDia: string; ateHora: string; texto: string; local: string; agenda: string; cor: number }
/** O que vai numa lista: nota, que dá para apagar, ou evento, que é só de ver. */
export interface Item { chave: string; dia: string; hora: string; texto: string; nota?: number; evento?: Evento }

/** As cores das agendas são as dos medidores, que todo tema já tem. */
export const cores = ["var(--cor-cpu)", "var(--cor-rede)", "var(--cor-disco)", "var(--cor-mem)", "var(--cor-gpu)"];
export const nomesDasCores = ["Azul", "Verde", "Laranja", "Roxo", "Rosa"];
export const corDe = (n: number) => cores[n % cores.length];

/** Data local em AAAA-MM-DD. O toISOString daria o dia de Londres. */
export const chave = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
export const deChave = (c: string) => { const [a, m, d] = c.split("-").map(Number); return new Date(a, m - 1, d); };
const horaDe = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

const daNota = (n: NotaLida): Item => ({ chave: `n${n.id}`, dia: n.dia, hora: n.hora, texto: n.texto, nota: n.id });
const doEvento = (e: Evento, i: number): Item => ({ chave: `e${i}-${e.dia}-${e.hora}-${e.texto}`, dia: e.dia, hora: e.hora, texto: e.texto, evento: e });
const ordem = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
/** Dos que acabam na hora em que começam, vale o começo. */
const acabou = (e: Evento, hoje: string, hora: string) => e.ateDia < hoje || (e.ateDia === hoje && !!e.hora && (e.ateHora <= hora && !(e.dia === hoje && e.ateHora === e.hora && e.hora === hora)));

/** De agora em diante. Nota sai da lista quando passa da hora; evento, só quando acaba. */
export function proximos(notas: NotaLida[], eventos: Evento[], agora: Date, maximo = Infinity): Item[] {
  const hoje = chave(agora), hora = horaDe(agora);
  // O que já vinha de outro dia, como uma viagem, fica depois do que é de hoje.
  const quando = (i: Item) => (i.dia < hoje ? `${hoje}~` : `${i.dia} ${i.hora}`);
  return [...notas.filter((n) => n.dia > hoje || (n.dia === hoje && (!n.hora || n.hora >= hora))).map(daNota), ...eventos.filter((e) => !acabou(e, hoje, hora)).map(doEvento)].sort((a, b) => ordem(quando(a), quando(b))).slice(0, maximo);
}
/** Tudo o que acontece num dia. De um evento de vários dias, só o primeiro tem hora. */
export const doDia = (notas: NotaLida[], eventos: Evento[], dia: string): Item[] =>
  [...notas.filter((n) => n.dia === dia).map(daNota), ...eventos.filter((e) => e.dia <= dia && e.ateDia >= dia).map((e, i) => ({ ...doEvento(e, i), dia, hora: e.dia === dia ? e.hora : "" }))].sort((a, b) => ordem(a.hora, b.hora));

/** As bolinhas de cada dia do calendário: até três, sem repetir a cor. */
export function marcas(notas: NotaLida[], eventos: Evento[], de: string, ate: string): Map<string, string[]> {
  const m = new Map<string, string[]>();
  const por = (dia: string, cor: string) => { const v = m.get(dia) ?? []; if (v.length < 3 && !v.includes(cor)) m.set(dia, [...v, cor]); };
  for (const n of notas) if (n.dia >= de && n.dia <= ate) por(n.dia, "var(--alerta)");
  for (const e of eventos) {
    if (e.ateDia < de || e.dia > ate) continue;
    for (const d = deChave(e.dia < de ? de : e.dia); chave(d) <= ate && chave(d) <= e.ateDia; d.setDate(d.getDate() + 1)) por(chave(d), corDe(e.cor));
  }
  return m;
}

/** "Hoje", "Amanhã", "sexta, 1 jan". */
export function nomeDoDia(dia: string, agora = new Date()) {
  const d = deChave(dia), longe = Math.round((d.getTime() - deChave(chave(agora)).getTime()) / 86400000);
  if (longe === 0) return "Hoje";
  if (longe === 1) return "Amanhã";
  if (longe === -1) return "Ontem";
  return `${d.toLocaleDateString("pt-BR", { weekday: "long" }).replace("-feira", "")}, ${d.toLocaleDateString("pt-BR", { day: "numeric", month: "short" }).replace(".", "").replace(" de ", " ")}`;
}
const diaCurto = (dia: string, agora: Date) => { const n = nomeDoDia(dia, agora); return n.includes(",") ? n.split(", ")[1] : n; };
/** "Hoje, 14:00", "Amanhã", "4 jan, 09:30". Do que já começou, diz até quando vai. */
export function quando(i: Pick<Item, "dia" | "hora" | "evento">, agora = new Date()) {
  const e = i.evento, hoje = chave(agora);
  if (e && (e.dia < hoje || (e.dia === hoje && e.hora && e.hora <= horaDe(agora)))) {
    if (e.ateDia > hoje) return `Até ${diaCurto(e.ateDia, agora).toLowerCase()}`;
    return e.hora ? (e.ateHora === "24:00" ? "Até meia-noite" : e.ateHora > horaDe(agora) ? `Até ${e.ateHora}` : "Agora") : "Até hoje";
  }
  return [diaCurto(i.dia, agora), i.hora].filter(Boolean).join(", ");
}
/** Para a dica do mouse: o texto, o horário, o lugar e de qual agenda. */
export function dica(i: Item) {
  const e = i.evento;
  if (!e) return i.texto;
  return [e.texto, e.hora ? (e.ateHora !== e.hora || e.ateDia !== e.dia ? `${e.hora} às ${e.ateHora === "24:00" ? "00:00" : e.ateHora}` : e.hora) : "Dia todo", e.local, e.agenda].filter(Boolean).join("\n");
}
