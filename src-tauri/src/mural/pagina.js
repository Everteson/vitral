// Vai na frente de toda página do Mural: dá a ela as funções que o Wallpaper Engine daria.
// `DADOS` chega de fora: { quadros, volume, ajuste, opcoes, arquivos }.
(() => {
  if (window !== window.top) return;
  const porta = window.chrome?.webview, falar = (t) => porta?.postMessage(t);
  let quadros = DADOS.quadros, parada = false;

  // ---------- quadros por segundo ----------
  // Todos os pedidos de um mesmo quadro andam juntos, no ritmo que a pessoa escolheu.
  const pedir = window.requestAnimationFrame.bind(window);
  let fila = new Map(), conta = 0, marcado = false, antes = -1e9;
  const rodar = (agora) => {
    marcado = false;
    // Meio quadro de folga: sem ela, 60 numa tela de 60 viraria 30.
    if (parada || agora - antes < 1000 / quadros - 4) { if (!parada) marcar(); return; }
    antes = Math.max(antes + 1000 / quadros, agora - 1000 / quadros);
    const v = fila; fila = new Map();
    for (const f of v.values()) try { f(agora); } catch (e) { reportError(e); }
  };
  const marcar = () => { if (!marcado && !parada && fila.size) { marcado = true; pedir(rodar); } };
  window.requestAnimationFrame = (f) => { fila.set(++conta, f); marcar(); return conta; };
  window.cancelAnimationFrame = (n) => { fila.delete(n); };

  // ---------- opções do autor ----------
  let ouvinte, pronta = false;
  const chamar = (nome, ...x) => { const f = ouvinte?.[nome]; if (typeof f === "function") try { f.apply(ouvinte, x); } catch (e) { reportError(e); } };
  const contar = () => { olharEstilos(DADOS.opcoes); chamar("applyGeneralProperties", { fps: quadros }); chamar("applyUserProperties", structuredClone(DADOS.opcoes)); };
  Object.defineProperty(window, "wallpaperPropertyListener", { configurable: true, get: () => ouvinte, set: (v) => { ouvinte = v; if (pronta) setTimeout(contar); } });
  addEventListener("load", () => setTimeout(() => { pronta = true; contar(); }));
  window.wallpaperRequestRandomFileForProperty = (nome, f) => setTimeout(() => f?.(nome, ""));

  // ---------- música ----------
  const deSom = [], deMusica = { estado: [], dados: [], capa: [], toca: [], tempo: [] };
  let ultima;
  const registrar = (lista) => (f) => { if (typeof f !== "function") return; lista.push(f); falar("musica"); if (ultima) avisar(ultima); };
  window.wallpaperMediaIntegration = { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 };
  window.wallpaperRegisterAudioListener = (f) => { if (typeof f === "function") { deSom.push(f); falar("som"); } };
  window.wallpaperRegisterMediaStatusListener = registrar(deMusica.estado);
  window.wallpaperRegisterMediaPropertiesListener = registrar(deMusica.dados);
  window.wallpaperRegisterMediaThumbnailListener = registrar(deMusica.capa);
  window.wallpaperRegisterMediaPlaybackListener = registrar(deMusica.toca);
  window.wallpaperRegisterMediaTimelineListener = registrar(deMusica.tempo);
  const todos = (v, x) => { for (const f of v) try { f(x); } catch (e) { reportError(e); } };
  function avisar(m) {
    ultima = m;
    todos(deMusica.estado, { enabled: true });
    todos(deMusica.dados, { title: m.titulo, artist: m.artista, albumTitle: m.album, albumArtist: m.artista, subTitle: "", genres: "", contentType: "music" });
    todos(deMusica.toca, { state: m.estado });
    todos(deMusica.tempo, { position: m.posicao, duration: m.duracao });
    todos(deMusica.capa, { thumbnail: m.capa || "", primaryColor: "#404040", secondaryColor: "#808080", tertiaryColor: "#c0c0c0", textColor: "#ffffff", highContrastColor: "#ffffff" });
  }

  // ---------- volume e pausa ----------
  // A página pensa que o volume é o dela; o que sai é ele vezes o do Mural.
  const deles = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "volume"), querem = new WeakMap(), tocando = new Set(), tocar = HTMLMediaElement.prototype.play;
  // Os que já soaram ficam anotados, para o volume mudar com a página aberta.
  let midias = [];
  const vistas = new WeakSet();
  const acertar = (m) => {
    if (!vistas.has(m)) { vistas.add(m); midias = midias.filter((r) => r.deref()); midias.push(new WeakRef(m)); }
    deles.set.call(m, (querem.get(m) ?? 1) * DADOS.volume);
  };
  function volume(v) {
    DADOS.volume = v;
    for (const r of midias) { const m = r.deref(); if (m) acertar(m); }
    for (const c of contextos) { const g = saidas.get(c); if (g) g.gain.value = v; }
  }
  Object.defineProperty(HTMLMediaElement.prototype, "volume", { configurable: true, get() { return querem.get(this) ?? 1; }, set(v) { querem.set(this, Math.min(1, Math.max(0, +v || 0))); acertar(this); } });
  addEventListener("play", (e) => acertar(e.target), true);
  HTMLMediaElement.prototype.play = function () { acertar(this); return tocar.call(this); };
  const contextos = [], saidas = new WeakMap();
  if (window.AudioContext) {
    const Feito = window.AudioContext, destino = Object.getOwnPropertyDescriptor(BaseAudioContext.prototype, "destination");
    window.AudioContext = window.webkitAudioContext = class extends Feito { constructor(...x) { super(...x); contextos.push(this); } };
    Object.defineProperty(BaseAudioContext.prototype, "destination", { configurable: true, get() {
      const d = destino.get.call(this);
      if (!(this instanceof Feito)) return d;
      let g = saidas.get(this);
      if (!g) { g = this.createGain(); g.gain.value = DADOS.volume; g.connect(d); saidas.set(this, g); }
      return g;
    } });
  }
  function parar(sim) {
    if (sim === parada) return;
    parada = sim;
    chamar("setPaused", sim);
    if (sim) { for (const m of document.querySelectorAll("video, audio")) if (!m.paused) { tocando.add(m); m.pause(); } for (const c of contextos) if (c.state === "running") void c.suspend(); }
    else { for (const m of tocando) void m.play().catch(() => {}); tocando.clear(); for (const c of contextos) if (c.state === "suspended") void c.resume(); marcar(); }
  }

  // ---------- arquivos ----------
  // O autor escreve "file:///" na frente das imagens. Aqui a página só tem a pasta dela.
  const trocar = (t) => (typeof t === "string" && t.includes("file:///") ? t.replaceAll("file:///VITRAL/", DADOS.arquivos).replaceAll("file:///", "/") : t);
  const embrulhar = (onde, nome) => { const d = Object.getOwnPropertyDescriptor(onde, nome); if (d?.set) Object.defineProperty(onde, nome, { ...d, set(v) { d.set.call(this, trocar(v)); } }); };
  for (const t of [HTMLImageElement, HTMLMediaElement, HTMLSourceElement, HTMLIFrameElement]) embrulhar(t.prototype, "src");
  embrulhar(CSSStyleDeclaration.prototype, "cssText");
  const { setAttribute, getAttribute } = Element.prototype, { setProperty } = CSSStyleDeclaration.prototype;
  Element.prototype.setAttribute = function (n, v) { return setAttribute.call(this, n, trocar(v)); };
  CSSStyleDeclaration.prototype.setProperty = function (n, v, p) { return setProperty.call(this, n, trocar(v), p); };

  // `estilo.backgroundImage = ...` não dá para embrulhar: aqui se conserta depois, e só em quem usa um arquivo.
  let olhando = false;
  function olharEstilos(opcoes) {
    if (olhando || !Object.values(opcoes).some((o) => o.type === "file" && o.value)) return;
    olhando = true;
    new MutationObserver((v) => { for (const { target: e } of v) { const t = getAttribute.call(e, "style"); if (t?.includes("file:///")) setAttribute.call(e, "style", trocar(t)); } }).observe(document, { subtree: true, attributes: true, attributeFilter: ["style"] });
  }

  // ---------- cor e encaixe da pessoa ----------
  // A tela mostra a página mexida, mas o código dela continua recebendo o mouse nas medidas de antes.
  let vestida = false, corrigido = false;
  const mexida = () => { const a = DADOS.ajuste; return a.sx !== 1 || a.sy !== 1 || a.dx !== 0 || a.dy !== 0; };
  function corrigirMouse() {
    if (corrigido) return;
    corrigido = true;
    for (const [nome, eixo] of [["clientX", "x"], ["clientY", "y"], ["pageX", "x"], ["pageY", "y"], ["x", "x"], ["y", "y"]]) {
      const d = Object.getOwnPropertyDescriptor(MouseEvent.prototype, nome);
      if (d?.get) Object.defineProperty(MouseEvent.prototype, nome, { ...d, get() {
        const v = d.get.call(this);
        if (!this.isTrusted || !mexida()) return v;
        const meio = (eixo === "x" ? innerWidth : innerHeight) / 2;
        return meio + (v - meio - DADOS.ajuste["d" + eixo]) / DADOS.ajuste["s" + eixo];
      } });
    }
  }
  function vestir() {
    const e = document.documentElement, a = DADOS.ajuste;
    if (!e || (!vestida && !a.filtro && !mexida())) return;
    vestida = true;
    if (mexida()) corrigirMouse();
    const por = (n, v) => (v ? setProperty.call(e.style, n, v, "important") : e.style.removeProperty(n));
    por("filter", a.filtro);
    por("transform", mexida() ? `translate(${a.dx}px, ${a.dy}px) scale(${a.sx}, ${a.sy})` : "");
    por("transform-origin", mexida() ? `${innerWidth / 2}px ${innerHeight / 2}px` : "");
  }
  vestir();
  addEventListener("DOMContentLoaded", vestir);
  addEventListener("load", vestir);

  porta?.addEventListener("message", ({ data: m }) => {
    if (m.som) todos(deSom, m.som);
    else if (m.musica) avisar(m.musica);
    else if (m.opcoes) { Object.assign(DADOS.opcoes, m.opcoes); olharEstilos(m.opcoes); chamar("applyUserProperties", m.opcoes); }
    else if (m.ajuste) { DADOS.ajuste = m.ajuste; volume(m.volume); vestir(); }
    else if ("parar" in m) parar(m.parar);
  });
})();
