// As condições do autor: "a.value && !(b.value == 2)". Lidas aqui, uma por uma, sem nunca executar o texto dele.
type Valores = (nome: string) => unknown;
/** A opção aparece? Uma escrita que não dá para entender deixa ela à vista. */
export function aparece(condicao: string, valor: Valores): boolean {
  if (!condicao.trim()) return true;
  const partes = condicao.match(/\s*("[^"]*"|'[^']*'|-?\d+(?:\.\d+)?|[A-Za-z_$][\w$]*(?:\.[\w$]+)*|===|!==|==|!=|>=|<=|&&|\|\||[!()<>]|\S)/g)?.map((x) => x.trim()) ?? [];
  let i = 0;
  const erro = () => { throw new Error("não entendi"); };
  function simples(): unknown {
    const t = partes[i++] ?? erro();
    if (t === "!") return !simples();
    if (t === "(") { const v = ou(); if (partes[i++] !== ")") erro(); return v; }
    if (/^["']/.test(t)) return t.slice(1, -1);
    if (/^-?\d/.test(t)) return +t;
    if (t === "true" || t === "false") return t === "true";
    const nome = /^([\w$]+)\.value$/.exec(t);
    return nome ? valor(nome[1]) : erro();
  }
  function conta(): unknown {
    const a = simples(), op = partes[i];
    if (!/^([=!]==?|[<>]=?)$/.test(op ?? "")) return a;
    i++;
    const b = simples();
    // Os autores misturam o número com o texto dele: "1" e 1 são o mesmo.
    // eslint-disable-next-line eqeqeq
    const igual = (a as string) == (b as string);
    switch (op) { case "==": case "===": return igual; case "!=": case "!==": return !igual; case ">": return +(a as number) > +(b as number); case "<": return +(a as number) < +(b as number); case ">=": return +(a as number) >= +(b as number); default: return +(a as number) <= +(b as number); }
  }
  function e(): unknown { let v = conta(); while (partes[i] === "&&") { i++; const x = conta(); v = v && x; } return v; }
  function ou(): unknown { let v = e(); while (partes[i] === "||") { i++; const x = e(); v = v || x; } return v; }
  try { const v = ou(); return i === partes.length ? !!v : true; } catch { return true; }
}
/** A cor do autor são três números de 0 a 1. */
export const emHexa = (v: unknown) => `#${String(v).trim().split(/\s+/).slice(0, 3).map((x) => Math.round(Math.min(1, Math.max(0, +x || 0)) * 255).toString(16).padStart(2, "0")).join("").padEnd(6, "0")}`;
export const deHexa = (h: string) => [1, 3, 5].map((i) => +(parseInt(h.slice(i, i + 2), 16) / 255).toFixed(5)).join(" ");
