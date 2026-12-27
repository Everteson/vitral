// Clima do Open-Meteo e nome da cidade do OpenStreetMap, os dois gratuitos e sem conta.
// Recebem só a coordenada arredondada em cerca de 1 km, nada sobre a pessoa.
import { config, type Cidade } from "./config";
import type { NomeIcone } from "./Icone.vue";
import { localNome, localWindows } from "./ponte";

const SEM_NOME = "Local do Windows";

export interface Hora { hora: number; graus: number; codigo: number; dia: boolean }
export interface Clima { cidade: string; graus: number; codigo: number; dia: boolean; umidade: number; vento: number; horas: Hora[] }

const nomes: [number[], string][] = [
  [[0], "Céu limpo"], [[1], "Quase limpo"], [[2], "Parcialmente nublado"], [[3], "Nublado"], [[45, 48], "Neblina"],
  [[51, 53, 55, 56, 57], "Garoa"], [[61, 66, 80], "Chuva fraca"], [[63, 81], "Chuva"], [[65, 67, 82], "Chuva forte"],
  [[71, 73, 75, 77, 85, 86], "Neve"], [[95, 96, 99], "Tempestade"],
];
export const descrever = (codigo: number) => nomes.find(([c]) => c.includes(codigo))?.[1] ?? "Sem descrição";

export function iconeDoClima(codigo: number, dia: boolean): NomeIcone {
  if (codigo <= 1) return dia ? "sol" : "lua";
  if (codigo === 2) return dia ? "parcial" : "clima";
  if (codigo === 3) return "clima";
  if (codigo === 45 || codigo === 48) return "neblina";
  if (codigo >= 95) return "tempestade";
  return (codigo >= 71 && codigo <= 77) || codigo === 85 || codigo === 86 ? "neve" : "chuva";
}

async function pedir<T>(url: string): Promise<T> {
  const r = await fetch(url, { signal: AbortSignal.timeout(10000) }).catch(() => { throw new Error("Sem resposta do serviço de clima."); });
  if (!r.ok) throw new Error(`O serviço de clima respondeu ${r.status}.`);
  return r.json();
}

export async function buscarCidades(nome: string): Promise<Cidade[]> {
  type Achado = { name: string; admin1?: string; country?: string; latitude: number; longitude: number };
  const q = new URLSearchParams({ name: nome, count: "6", language: "pt", format: "json" });
  const r = await pedir<{ results?: Achado[] }>(`https://geocoding-api.open-meteo.com/v1/search?${q}`);
  const curto = (v: number) => Math.round(v * 100) / 100;
  return (r.results ?? []).map((a) => ({ nome: a.name, regiao: [a.admin1, a.country].filter(Boolean).join(", "), lat: curto(a.latitude), lon: curto(a.longitude) }));
}

/** O Windows entrega só a coordenada. O nome é buscado uma vez por lugar e fica guardado. */
async function nomeDoLugar(lat: number, lon: number) {
  const chave = `lugar:${lat},${lon}`, salvo = localStorage.getItem(chave);
  if (salvo) return salvo;
  // O nome é um detalhe: se demorar, o clima aparece sem ele.
  const demorou = new Promise<null>((r) => setTimeout(r, 6000, null));
  const nome = await Promise.race([localNome(lat, lon).catch(() => null), demorou]);
  if (!nome) return SEM_NOME;
  Object.keys(localStorage).filter((k) => k.startsWith("lugar:")).forEach((k) => localStorage.removeItem(k));
  localStorage.setItem(chave, nome);
  return nome;
}

/** O lugar vem do Windows ou da cidade escolhida, conforme a configuração. Vale por 15 minutos. */
export async function lerClima(): Promise<Clima | null> {
  const para = JSON.stringify(config.value.clima);
  const salvo = JSON.parse(localStorage.getItem("clima") ?? "null") as { para: string; quando: number; clima: Clima } | null;
  if (salvo?.para === para && salvo.clima.cidade !== SEM_NOME && Date.now() - salvo.quando < 15 * 60000) return salvo.clima;
  const clima = await consultar();
  if (clima) localStorage.setItem("clima", JSON.stringify({ para, quando: Date.now(), clima }));
  return clima;
}

async function consultar(): Promise<Clima | null> {
  const { usarWindows, cidade } = config.value.clima;
  let lugar: { nome: string; lat: number; lon: number } | null = cidade;
  if (usarWindows) {
    const l = await localWindows().catch((e) => { throw new Error(String(e)); });
    lugar = { nome: l.cidade ?? (await nomeDoLugar(l.lat, l.lon)), lat: l.lat, lon: l.lon };
  }
  if (!lugar) return null;
  const q = new URLSearchParams({
    latitude: String(lugar.lat), longitude: String(lugar.lon), timezone: "auto", timeformat: "unixtime", forecast_hours: "24",
    current: "temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m,is_day", hourly: "temperature_2m,weather_code,is_day",
  });
  type R = { current: Record<string, number>; hourly: Record<string, number[]> };
  const { current: c, hourly: h } = await pedir<R>(`https://api.open-meteo.com/v1/forecast?${q}`);
  return {
    cidade: lugar.nome, graus: Math.round(c.temperature_2m), codigo: c.weather_code, dia: !!c.is_day, umidade: c.relative_humidity_2m, vento: Math.round(c.wind_speed_10m),
    horas: h.time.map((t, i) => ({ hora: t * 1000, graus: Math.round(h.temperature_2m[i]), codigo: h.weather_code[i], dia: !!h.is_day[i] })),
  };
}
