// Compactado com senha: quem precisa dela pergunta aqui, e a caixa aparece em `Obras.vue`. O Rust lembra da senha até o Vitral fechar.
import { shallowRef } from "vue";
import { acervoSenha } from "../ponte";
export const pedindo = shallowRef<{ arquivo: string; errada: boolean; responder: (senha: string | null) => void } | null>(null);
const perguntar = (arquivo: string, errada: boolean) => new Promise<string | null>((ok) => { pedindo.value?.responder(null); pedindo.value = { arquivo, errada, responder: (s) => { pedindo.value = null; ok(s); } }; });
/** Faz, e se faltar a senha pergunta e tenta de novo. */
export async function comSenha<T>(caminho: string, fazer: () => Promise<T>): Promise<T> {
  for (;;) {
    try { return await fazer(); } catch (e) {
      const errada = String(e) === "SENHA_ERRADA";
      if (!errada && String(e) !== "SENHA") throw e;
      const s = await perguntar(caminho, errada);
      if (s === null) throw "Esse compactado precisa da senha.";
      await acervoSenha(caminho, s);
    }
  }
}
