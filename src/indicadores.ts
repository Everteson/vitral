// Rede, som e bateria: o Windows desenha os dele por conta própria, então a barra de cima e a bandeja desenham os nossos.
import type { NomeIcone } from "./Icone.vue";
import type { EstadoTopo, IconeBandeja } from "./ponte";

const redes: Record<EstadoTopo["rede"]["tipo"], [NomeIcone, string]> = { cabo: ["cabo", "Rede por cabo"], wifi: ["wifi", "Wi-Fi"], nenhuma: ["semRede", "Sem internet"] };
export const semSom = (e?: EstadoTopo) => !e || e.mudo || !e.volume;
export const iconeRede = (e?: EstadoTopo) => redes[e?.rede.tipo ?? "nenhuma"][0];
export const sobreRede = (e?: EstadoTopo) => `${redes[e?.rede.tipo ?? "nenhuma"][1]}${e?.rede.nome ? `: ${e.rede.nome}` : ""}`;
export const sobreSom = (e?: EstadoTopo) => `Volume ${semSom(e) ? "mudo" : `${Math.round((e?.volume ?? 0) * 100)}%`}`;

/** Como ícones da bandeja, para ordenar e esconder igual aos dos apps. */
export function indicadores(e?: EstadoTopo): IconeBandeja[] {
  if (!e) return [];
  const um = (id: string, icone: NomeIcone, dica: string): IconeBandeja => ({ id, app: id, dica, imagem: null, icone });
  const v = [um("rede", iconeRede(e), sobreRede(e))];
  if (e.volume != null) v.push(um("som", semSom(e) ? "mudo" : "volume", sobreSom(e)));
  if (e.bateria) v.push(um("bateria", "bateria", `Bateria ${e.bateria.nivel}%${e.bateria.carregando ? ", na tomada" : ""}`));
  return v;
}
