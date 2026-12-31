// O que cada peça do PC mostra no Desempenho: o gráfico, os números de agora e a ficha dela.
import type { Leitura, Maquina, Pecas, PortaAberta, SaudeDoDisco, Um } from "../ponte";
import { bytes, duracao, inteiroDe, num, pct, porSegundo, velocidade } from "./estado";

export type Fato = [nome: string, valor: string];
export interface Quem { nome: string; exe: string; valor: string; pid: number }
export interface Parte { nome: string; valor: number; texto: string }
export interface Peca {
  id: string; cor: string; nome: string; sobre: string; agora: string; valor: (m: Maquina) => number; outra?: (m: Maquina) => number; max: number; teto: string; legenda?: [string, string];
  fatos: Fato[]; ficha: Fato[]; saude?: { estado: string; ruim: boolean; texto: string; fatos: Fato[] }; /** Do que ela está cheia. */ partes?: Parte[]; quem?: { titulo: string; lista: Quem[]; falta?: string }; tabela?: { titulo: string; colunas: string[]; linhas: string[][] };
}
const graus = (g: number | null | undefined): Fato[] => (g === null || g === undefined ? [] : [["Temperatura", `${num(g)} °C`]]);
const com = (nome: string, v: string | number | null | undefined, como: (v: never) => string = String): Fato[] => (v ? [[nome, como(v as never)]] : []);
const ms = (v: number) => `${num(v, v < 10 ? 1 : 0)} ms`;

/** Os que mais usam, somados por app. */
function maiores(l: Leitura, conta: (p: Um) => number, mostrar: (v: number) => string, quantos = 5): Quem[] {
  const v = l.grupos.map((g) => ({ nome: g.nome, exe: g.exe, soma: 0, maior: -1, pid: 0 }));
  for (const p of l.processos) { const g = v[p.grupo], n = conta(p); g.soma += n; if (n > g.maior) { g.maior = n; g.pid = p.pid; } }
  return v.filter((g) => g.soma > 0).sort((a, b) => b.soma - a.soma).slice(0, quantos).map((g) => ({ nome: g.nome, exe: g.exe, pid: g.pid, valor: mostrar(g.soma) }));
}
function saudeDe(s: SaudeDoDisco, prato: boolean): Peca["saude"] {
  const estranho = (s.trocados ?? 0) + (s.ruins ?? 0) + (s.perdidas ?? 0) > 0, acaba = s.vida !== null && s.vida <= 10;
  const anos = s.horas && s.horas > 8760 ? `, ${num(s.horas / 8760, 1)} anos` : "";
  return {
    ruim: s.falha || estranho || acaba,
    estado: s.falha ? "Vai falhar" : estranho ? "Atenção" : acaba ? "No fim da vida" : "Boa",
    texto: s.falha ? "O próprio disco avisa que está para falhar. Copie o que importa agora." : estranho ? "Ele já teve erro. Pode durar anos, mas não deixe nele a única cópia de nada." : acaba ? "O desgaste está perto do limite. Vale planejar a troca." : "O disco não conta nenhum erro.",
    fatos: [...(s.vida !== null ? ([["Vida que resta", `${s.vida}%`]] as Fato[]) : []), ...com("Tempo ligado", s.horas, (h: number) => `${inteiroDe(h)} h${anos}`), ...com("Vezes que ligou", s.ligou, inteiroDe as never), ...com("Gravou na vida toda", s.gravou, (b: number) => bytes(b)), ...(s.trocados !== null ? ([["Setores trocados", inteiroDe(s.trocados)]] as Fato[]) : []), ...(prato && s.ruins !== null ? ([["Setores com defeito", inteiroDe(s.ruins)]] as Fato[]) : []), ...(s.perdidas !== null ? ([["Leituras perdidas", inteiroDe(s.perdidas)]] as Fato[]) : [])],
  };
}
/** Até quatro, um por um. Com mais, do mais frio ao mais quente. */
function porNucleo(l: Leitura): Fato[] {
  const g = l.graus; if (!g.length || (l.blocos && g.length < 2)) return [];
  return [[l.blocos ? "Cada bloco" : "Cada núcleo", `${g.length > 4 ? `${num(Math.min(...g))} a ${num(Math.max(...g))}` : g.map((x) => num(x)).join(", ")} °C`]];
}
const SEM_ADMIN = "Para ver por programa, ligue o modo administrador nas configurações do Pulso.";

export function pecasDe(l: Leitura, p: Pecas | undefined, passado: Maquina[], portas: PortaAberta[] | undefined): Peca[] {
  const m = l.pc, d = m.detalhe, alto = (f: (m: Maquina) => number, piso: number) => Math.max(piso, ...passado.map(f)) * 1.1, v: Peca[] = [];
  v.push({
    id: "cpu", cor: "cpu", nome: "Processador", sobre: m.cpuNome, agora: [`${num(m.cpu)}%`, `${num(m.mhz / 1000, 2)} GHz`, m.cpuGraus !== null && `${num(m.cpuGraus)} °C`].filter(Boolean).join(", "), valor: (x) => x.cpu, outra: (x) => x.nucleo, max: 100, teto: "100%", legenda: ["Tudo", "Só o Windows"],
    fatos: [["Uso", `${num(m.cpu)}%`], ["Velocidade", `${num(m.mhz / 1000, 2)} GHz`], ...graus(m.cpuGraus), ...porNucleo(l), ...com("Energia", m.cpuWatts, (w: number) => `${num(w)} W`), ["Gasto pelo Windows", `${num(m.nucleo)}%`], ["Processos", inteiroDe(l.processos.length)], ["Threads", inteiroDe(m.threads)], ["Alças", inteiroDe(m.alcas)], ["Trocas de tarefa", `${inteiroDe(Math.round(m.trocas))}/s`], ["Interrupções", `${inteiroDe(Math.round(m.interrupcoes))}/s`], ["Esperando a vez", inteiroDe(Math.round(m.fila))], ["Ligado há", duracao(m.ligadoMs / 1000)]],
    ficha: p ? [["Núcleos", `${p.nucleos}, com ${p.logicos} threads`], ["Velocidade de fábrica", `${num(p.base / 1000, 2)} GHz`], ["Cache L1", bytes(p.cacheL1, 0)], ["Cache L2", bytes(p.cacheL2, 0)], ["Cache L3", bytes(p.cacheL3, 0)], ...com("Encaixe", p.encaixeCpu), ["Virtualização", p.virtualLigada ? "Ligada" : "Desligada"], ...com("Placa-mãe", p.placaMae), ...com("BIOS", p.bios)] : [],
    quem: { titulo: "Quem mais usa", lista: maiores(l, (x) => x.cpu, pct) },
  });
  const comprimida = l.processos.find((x) => x.arquivo.toLowerCase() === "memory compression")?.mem ?? 0, uso = Math.max(0, m.mem - d.modificada - comprimida);
  v.push({
    id: "mem", cor: "mem", nome: "Memória", sobre: p?.memoria ? `${num(m.memTotal / 2 ** 30)} GB ${p.memoria}` : "", agora: `${num(m.mem / 2 ** 30, 1)} de ${num(m.memTotal / 2 ** 30, 1)} GB`, valor: (x) => x.mem, max: m.memTotal, teto: bytes(m.memTotal),
    partes: [{ nome: "Em uso", valor: uso, texto: bytes(uso) }, { nome: "Comprimida", valor: comprimida, texto: bytes(comprimida) }, { nome: "A gravar no disco", valor: d.modificada, texto: bytes(d.modificada) }, { nome: "Em espera", valor: d.espera, texto: bytes(d.espera) }, { nome: "Livre", valor: d.livre, texto: bytes(d.livre) }],
    fatos: [["Em uso", bytes(m.mem)], ["Disponível", bytes(m.memTotal - m.mem)], ["Em cache", bytes(m.cache)], ["Prometida", `${bytes(m.confirmada)} de ${bytes(m.confirmadaMax)}`], ["Arquivo de paginação", bytes(Math.max(0, m.confirmadaMax - m.memTotal))], ["Do Windows, paginável", bytes(d.nucleoPag)], ["Do Windows, fixa", bytes(d.nucleoFixa)], ["Faltas de página", `${inteiroDe(Math.round(d.faltas))}/s`], ["Buscadas no disco", `${inteiroDe(Math.round(d.doDisco))}/s`]],
    ficha: p ? [...com("Velocidade", p.mts, (n: number) => `${n} MT/s`), ...(p.barramento ? ([["Barramento", `${p.barramento} bits, em ${p.canais} ${p.canais > 1 ? "canais" : "canal"}`], ["Banda máxima", `${num(p.banda / 1e9, 1)} GB/s`]] as Fato[]) : []), ...com("Encaixes", p.encaixes, (n: number) => `${p.pentes.length} de ${n} usados`), ...com("Reservada ao hardware", p.instalada > m.memTotal ? p.instalada - m.memTotal : 0, (n: number) => bytes(n))] : [],
    tabela: p?.pentes.length ? { titulo: "Pentes", colunas: ["Encaixe", "Tamanho", "Velocidade", "Barramento", "Tensão", "Marca", "Modelo"], linhas: p.pentes.map((x) => [[x.canal && `Canal ${x.canal}`, x.lugar].filter(Boolean).join(", "), `${bytes(x.tamanho, 0)} ${x.tipo}`, x.mtsMax > x.mts ? `${x.mts} de ${x.mtsMax} MT/s` : `${x.mts} MT/s`, x.barramento ? `${x.barramento} bits${x.fileiras ? `, ${x.fileiras} ${x.fileiras > 1 ? "fileiras" : "fileira"}` : ""}` : "", x.volts ? `${num(x.volts, 2)} V` : "", x.marca, x.modelo]) } : undefined,
    quem: { titulo: "Quem mais usa", lista: maiores(l, (x) => x.mem, bytes) },
  });
  for (const k of m.discos) {
    const f = (x: Maquina) => x.discos.find((y) => y.nome === k.nome), u = p?.discos.find((x) => x.nome === k.nome), soma = (x: Maquina) => (f(x)?.le ?? 0) + (f(x)?.grava ?? 0), max = alto(soma, 1e6);
    v.push({
      id: `disco ${k.nome}`, cor: "disco", nome: `Disco ${k.nome}`, sobre: u?.modelo ?? "", agora: [`${num(k.uso)}%`, porSegundo(k.le + k.grava), k.graus !== null && `${k.graus} °C`].filter(Boolean).join(", "), valor: soma, outra: (x) => f(x)?.grava ?? 0, max, teto: porSegundo(max), legenda: ["Tudo", "Só gravando"],
      fatos: [["Ocupado", `${num(k.uso)}%`], ["Lendo", porSegundo(k.le)], ["Gravando", porSegundo(k.grava)], ...graus(k.graus), ["Leituras", `${inteiroDe(Math.round(k.leituras))}/s`], ["Gravações", `${inteiroDe(Math.round(k.gravacoes))}/s`], ["Resposta ao ler", ms(k.esperaLe)], ["Resposta ao gravar", ms(k.esperaGrava)], ["Pedidos na fila", inteiroDe(Math.round(k.fila))]],
      ficha: u ? [["Tipo", u.tipo], ["Tamanho", bytes(u.total, 0)], ...com("Firmware", u.firmware), ...com("Setor", u.setor, (n: number) => bytes(n, 0)), ...(u.tipo.startsWith("SSD") ? ([["TRIM", u.trim ? "Ligado" : "Desligado"]] as Fato[]) : [])] : [],
      saude: u?.saude ? saudeDe(u.saude, u.tipo.startsWith("HD")) : undefined,
      tabela: u?.volumes.length ? { titulo: "Partições", colunas: ["Letra", "Nome", "Formato", "Livre", "Tamanho", "Usado"], linhas: u.volumes.map((x) => [x.letra, x.nome, x.sistema, bytes(x.livre), bytes(x.total), x.total ? `${num((1 - x.livre / x.total) * 100)}%` : ""]) } : undefined,
      quem: { titulo: "Quem mais usa os discos", lista: l.trafego ? maiores(l, (x) => { const t = l.trafego![x.pid]; return t ? t[0] + t[1] : 0; }, porSegundo) : [], falta: l.trafego ? "" : SEM_ADMIN },
    });
  }
  const r = p?.rede, t = m.trabalho, mr = alto((x) => x.desce + x.sobe, 1e5), ligadas = portas?.filter((x) => x.estado === "ligada"), porPid = new Map<number, number>();
  for (const x of ligadas ?? []) porPid.set(x.pid, (porPid.get(x.pid) ?? 0) + 1);
  v.push({
    id: "rede", cor: "rede", nome: r?.wifi ? "Wi-Fi" : "Rede", sobre: r?.nome ?? "", agora: `Desce ${porSegundo(m.desce)}, sobe ${porSegundo(m.sobe)}`, valor: (x) => x.desce + x.sobe, outra: (x) => x.sobe, max: mr, teto: porSegundo(mr), legenda: ["Tudo", "Só subindo"],
    fatos: [["Descendo", porSegundo(m.desce)], ["Subindo", porSegundo(m.sobe)], ["Uso da ligação", r?.vel ? pct((Math.max(m.desce, m.sobe) * 800) / r.vel) : "0"], ["Baixado desde que ligou", bytes(t.desceu)], ["Enviado desde que ligou", bytes(t.subiu)], ["Pacotes chegando", `${inteiroDe(Math.round(t.pacDesce))}/s`], ["Pacotes saindo", `${inteiroDe(Math.round(t.pacSobe))}/s`], ["Com erro", inteiroDe(t.erros)], ["Descartados", inteiroDe(t.perdidos)], ...(ligadas ? ([["Conexões abertas", inteiroDe(ligadas.length)]] as Fato[]) : [])],
    ficha: r?.nome ? [["Ligação", `${r.conexao}, ${velocidade(r.vel)}`], ...r.ipv4.map((x): Fato => ["Endereço IPv4", x]), ...com("Máscara", r.mascara), ...com("Roteador", r.roteador.join(", ")), ...com("DNS", r.dns.join(", ")), ["Endereço vem do", r.dhcp ? "Roteador (DHCP)" : "Fixo no Windows"], ...com("Endereço físico (MAC)", r.mac), ["Maior pacote (MTU)", `${inteiroDe(r.mtu)} bytes`], ...com("IPv6", r.ipv6.join(", "))] : [],
    quem: l.trafego ? { titulo: "Quem mais usa", lista: maiores(l, (x) => { const y = l.trafego![x.pid]; return y ? y[2] + y[3] : 0; }, porSegundo) } : { titulo: "Quem tem mais conexões", lista: maiores(l, (x) => porPid.get(x.pid) ?? 0, (n) => `${n}`), falta: SEM_ADMIN },
  });
  const g = m.gpu;
  if (g) {
    const f = g.ficha, motores: Record<string, string> = { "3D": "3D", Copy: "Copiar", VideoDecode: "Abrir vídeo", VideoEncode: "Gravar vídeo", "Compute_0": "Cálculo", "Compute_1": "Cálculo 2", VR: "Realidade virtual", OFA_0: "Movimento (OFA)", "Security": "Segurança", "JPEG Decode": "Abrir JPEG" };
    v.push({
      id: "gpu", cor: "gpu", nome: "Placa de vídeo", sobre: g.nome, agora: [pct(g.uso), g.graus !== null && `${g.graus} °C`, g.watts !== null && `${num(g.watts)} W`].filter(Boolean).join(", "), valor: (x) => x.gpu?.uso ?? 0, outra: g.mem ? (x) => (x.gpu?.memTotal ? (x.gpu.mem / x.gpu.memTotal) * 100 : 0) : undefined, max: 100, teto: "100%", legenda: g.mem ? ["Uso", "Memória dela"] : undefined,
      fatos: [["Uso", `${num(g.uso)}%`], ...graus(g.graus), ...com("Energia", g.watts, (w: number) => `${num(w)}${f?.wattsMax ? ` de ${num(f.wattsMax)}` : ""} W`), ...(g.mem ? ([["Memória", `${bytes(g.mem)} de ${bytes(g.memTotal)}`]] as Fato[]) : []), ...com("Velocidade", g.mhz, (n: number) => `${inteiroDe(n)} MHz`), ...com("Velocidade da memória", g.mhzMem, (n: number) => `${inteiroDe(n)} MHz`), ...(g.ventoinha !== null ? ([["Ventoinha", g.ventoinha ? `${g.ventoinha}%` : "Parada"]] as Fato[]) : []), ...(g.pcie ? ([["PCIe em uso", `${g.pcie[0]}.0 x${g.pcie[1]}`]] as Fato[]) : []), ...(g.estado !== null ? ([["Estado de energia", `P${g.estado}`]] as Fato[]) : []), ...g.motores.filter(([n]) => motores[n]).map(([n, u]): Fato => [motores[n], `${num(u)}%`])],
      ficha: f ? [...com("Driver", f.driver), ...com("Núcleos CUDA", f.nucleos, inteiroDe as never), ...com("Barramento da memória", f.barramento, (n: number) => `${n} bits`), ...com("Velocidade máxima", f.mhzMax, (n: number) => `${inteiroDe(n)} MHz`), ...com("Memória, no máximo", f.mhzMemMax, (n: number) => `${inteiroDe(n)} MHz`), ...(f.pcieMax ? ([["PCIe, no máximo aqui", `${f.pcieMax[0]}.0 x${f.pcieMax[1]}`]] as Fato[]) : []), ...com("BIOS dela", f.bios)] : [],
      quem: { titulo: "Quem mais usa", lista: maiores(l, (x) => x.gpu, pct) },
    });
  }
  return v;
}
