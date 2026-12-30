// node scripts/conferir-tema.mjs <pasta>   confere um tema com as mesmas regras do app.
// node scripts/conferir-tema.mjs           confere os exemplos, e se o TEMAS.md cita todas as variáveis e campos.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { bases, conferirCss, lerFicha, limites } from "../src/temas/ficha.ts";

const raiz = join(import.meta.dirname, ".."), ler = (p) => readFileSync(join(raiz, p), "utf8").replaceAll("\r\n", "\n");
const variaveis = (css) => [...new Set([...css.matchAll(/(?:^|[\s;{])(--[a-z0-9-]+)\s*:/g)].map((m) => m[1]))];
const usadas = [...new Set([...variaveis(ler("src/temas/base.css")), ...variaveis(ler("src/temas/vidro.css"))])];
let falhas = 0;
const falar = (certo, texto) => { console.log(`${certo ? "ok   " : "ERRO "} ${texto}`); if (!certo) falhas++; };

function tema(pasta) {
  const id = basename(resolve(pasta)), falta = ["tema.json", "tema.css"].filter((f) => !existsSync(join(pasta, f)));
  if (falta.length) return falar(false, `${id}: falta ${falta.join(" e ")}.`);
  const css = readFileSync(join(pasta, "tema.css"), "utf8"), { ficha, erros } = lerFicha(readFileSync(join(pasta, "tema.json"), "utf8"));
  const todos = [...erros, ...conferirCss(id, css)];
  falar(!todos.length, `${id}: ${todos.join(" ") || "tema certo."}`);
  // Daqui para baixo o tema funciona, mas vale olhar.
  const aviso = (t) => console.log(`aviso ${id}: ${t}`), raio = /--raio-painel:\s*([\d.]+)px/.exec(css)?.[1];
  if (ficha && raio !== undefined && +raio !== ficha.raioPainel) aviso(`--raio-painel é ${raio}px e raioPainel é ${ficha.raioPainel}. Use o mesmo valor.`);
  if (ficha?.comVidro && /--(curva|dura)\s*:/.test(css)) aviso("com vidro, mudar --curva ou --dura tira a animação de sincronia.");
  if (/animation[^;}]*infinite/.test(css)) aviso("animação que não para gasta processador o tempo todo.");
  const novas = variaveis(css).filter((v) => !usadas.includes(v) && !css.includes(`var(${v}`));
  if (novas.length) aviso(`variável que nenhuma tela usa: ${novas.join(", ")}.`);
}

if (process.argv[2]) tema(process.argv[2]);
else {
  const guia = ler("TEMAS.md");
  const semGuia = usadas.filter((v) => !guia.includes(`\`${v}\``)), inventadas = [...guia.matchAll(/`(--[a-z0-9-]+)`/g)].map((m) => m[1]).filter((v) => !usadas.includes(v));
  falar(!semGuia.length && !inventadas.length, `variáveis no TEMAS.md: ${semGuia.length ? `faltam ${semGuia.join(", ")}` : ""}${inventadas.length ? ` não existem ${inventadas.join(", ")}` : ""}${!semGuia.length && !inventadas.length ? `todas as ${usadas.length}` : ""}`);
  const campos = Object.keys(bases.vidro).filter((c) => !guia.includes(`| \`${c}\` |`));
  falar(!campos.length, `campos da ficha no TEMAS.md: ${campos.length ? `faltam ${campos.join(", ")}` : "todos"}`);
  for (const [c, [a, b]] of Object.entries(limites)) if (!guia.includes(`| \`${c}\` | ${a} a ${b} |`)) falar(false, `limite de ${c} no TEMAS.md não é ${a} a ${b}`);
  falar(guia.includes(ler("src/temas/vidro.css").replaceAll('[data-base="vidro"]', '[data-tema="meu-tema"]').trim()), "a base vidro no TEMAS.md é igual à do app");
  const classes = [...guia.split("### Classes")[1].split("## Regras")[0].matchAll(/`(\.[^`]+|button\.[^`]+)`/g)].flatMap((m) => m[1].match(/\.[a-z][a-z-]*/g)), telas = readdirSync(join(raiz, "src"), { recursive: true }).filter((f) => f.endsWith(".vue")).map((f) => ler(join("src", f))).join("\n");
  const mortas = [...new Set(classes)].filter((c) => !new RegExp(`["'\`\\s{]${c.slice(1)}["'\`\\s:}]`).test(telas));
  falar(!mortas.length, `classes do TEMAS.md: ${mortas.length ? `não existem mais ${mortas.join(", ")}` : `todas as ${new Set(classes).size} existem`}`);
  const pasta = join(raiz, "exemplos", "temas");
  if (existsSync(pasta)) for (const d of readdirSync(pasta)) tema(join(pasta, d));
}
process.exit(falhas ? 1 : 0);
