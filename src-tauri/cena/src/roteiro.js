// O que os roteiros das cenas esperam encontrar. Eles so mexem na propria cena: nao ha disco, rede nem janela aqui.
(() => {
  const n = (v) => +v || 0;
  const ler = (a) => (Array.isArray(a) ? a : typeof a === "string" ? a.trim().split(/[\s,]+/).map(Number) : a && typeof a === "object" ? [a.x, a.y, a.z] : [a, a, a]);
  const faz = (eixos) => class V {
    constructor(...a) { const v = a.length === 1 ? ler(a[0]) : a; eixos.forEach((e, i) => (this[e] = n(v[i]))); }
    _(o, f) { const b = ler(o); return new this.constructor(...eixos.map((e, i) => f(this[e], n(b[i])))); }
    add(o) { return this._(o, (a, b) => a + b); } subtract(o) { return this._(o, (a, b) => a - b); } multiply(o) { return this._(o, (a, b) => a * b); } divide(o) { return this._(o, (a, b) => a / b); }
    min(o) { return this._(o, Math.min); } max(o) { return this._(o, Math.max); } mix(o, t) { return this._(o, (a, b) => a + (b - a) * t); } copy() { return this._(0, (a) => a); } abs() { return this._(0, Math.abs); } floor() { return this._(0, Math.floor); }
    dot(o) { const b = ler(o); return eixos.reduce((s, e, i) => s + this[e] * n(b[i]), 0); } lengthSqr() { return this.dot(this); } length() { return Math.sqrt(this.dot(this)); } normalize() { return this.divide(this.length() || 1); } equals(o) { const b = ler(o); return eixos.every((e, i) => this[e] === n(b[i])); }
    cross(o) { return new V(this.y * o.z - this.z * o.y, this.z * o.x - this.x * o.z, this.x * o.y - this.y * o.x); } perpendicular() { return new V(this.y, -this.x); }
    get r() { return this.x; } set r(v) { this.x = v; } get g() { return this.y; } set g(v) { this.y = v; } get b() { return this.z; } set b(v) { this.z = v; }
    toString() { return eixos.map((e) => this[e]).join(" "); }
  };
  const Vec2 = faz(["x", "y"]), Vec3 = faz(["x", "y", "z"]), Vec4 = faz(["x", "y", "z", "w"]);
  const guarda = {}, sons = [], camadas = [], ordem = [], criadas = [], roteiros = [], relogios = new Set(), avisos = [];
  const seg = () => { const d = new Date(); return (d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds()) / 86400; };
  const esperar = (f, ms, repete) => { const r = { f, em: engine.runtime + n(ms) / 1000, cada: repete ? Math.max(0.001, n(ms) / 1000) : 0 }; relogios.add(r); return () => relogios.delete(r); };
  const engine = { frametime: 0, runtime: 0, timeOfDay: 0, canvasSize: new Vec2(0, 0), screenResolution: new Vec2(0, 0), userProperties: {}, AUDIO_RESOLUTION_16: 16, AUDIO_RESOLUTION_32: 32, AUDIO_RESOLUTION_64: 64,
    getTimeOfDay: seg, isDesktopDevice: () => true, isMobileDevice: () => false, isTabletDevice: () => false, isWallpaper: () => true, isScreensaver: () => false, isRunningInEditor: () => false, isPortrait: () => engine.screenResolution.y > engine.screenResolution.x, isLandscape: () => engine.screenResolution.x >= engine.screenResolution.y,
    registerAudioBuffers(q) { q = [16, 32, 64].includes(q) ? q : 64; const s = { q, left: new Float32Array(q), right: new Float32Array(q), average: new Float32Array(q) }; sons.push(s); return s; }, registerAsset: (a) => a, openUserShortcut() {}, setTimeout: (f, ms) => esperar(f, ms, false), setInterval: (f, ms) => esperar(f, ms, true) };
  const mudo = () => ({ rate: 1, fps: 30, frameCount: 1, duration: 1, name: "", play() {}, pause() {}, stop() {}, isPlaying: () => false, getFrame: () => 0, setFrame() {}, setBlend() {}, addEndedCallback() {}, join() {} });
  const input = { cursorWorldPosition: new Vec3(0, 0, 0), cursorScreenPosition: new Vec2(0, 0), cursorLeftDown: false };
  const thisScene = { getLayer: (q) => (typeof q === "number" ? ordem[q] : camadas.find((c) => c.name === q)), enumerateLayers: () => [...ordem], getLayerCount: () => ordem.length, getLayerIndex: (q) => ordem.findIndex((c) => c === q || c.name === q), getInitialLayerConfig: () => ({}), createLayer: (q) => {
      // Quem desenha pega a lista assim que os roteiros comecam.
      const c = typeof q === "string" ? { image: q } : { ...q }, o = nova({ nome: c.name ?? "", id: -1000 - criadas.length, origin: c.origin, scale: c.scale, angles: c.angles, color: c.color, alpha: c.alpha, visible: c.visible, text: c.text });
      if (criadas.length < 512) { camadas.push(o); ordem.push(o); criadas.push({ ...c, id: o.id, __de: quem }); }
      return o;
    }, destroyLayer: (q) => { const o = typeof q === "object" ? q : thisScene.getLayer(q); if (o) o.visible = false; }, sortLayer: (q, para) => { const i = thisScene.getLayerIndex(q); if (i >= 0) ordem.splice(Math.max(0, n(para)), 0, ...ordem.splice(i, 1)); }, on() {}, getCameraTransforms: () => ({ eye: new Vec3(0, 0, 1), center: new Vec3(0, 0, 0), up: new Vec3(0, 1, 0), zoom: 1 }), setCameraTransforms() {}, bloom: false, bloomstrength: 0, bloomthreshold: 0, clearcolor: new Vec3(0, 0, 0) };
  let quem = "";
  const mexe = { parallaxDepth: 3, _toca: 0, origin: 3, scale: 3, angles: 3, color: 3, alpha: 1, visible: 0, text: 0, _quadro: 0 };
  function nova(c) {
    const o = { name: c.nome, id: c.id, _pai: c.pai, origin: new Vec3(c.origin ?? 0), scale: new Vec3(c.scale ?? 1), angles: new Vec3(c.angles ?? 0), color: new Vec3(c.color ?? 1), alpha: c.alpha ?? 1, visible: c.visible ?? true, text: c.text ?? "", size: new Vec2(c.size ?? 0), volume: 1, pointsize: c.pointsize ?? 0, horizontalalign: c.h ?? "center", verticalalign: c.v ?? "center", parallaxDepth: new Vec2(c.fundo ?? 1), _quadro: null, _toca: true,
      getParent: () => camadas.find((x) => x.id === c.pai && c.pai != null), getChildren: () => camadas.filter((x) => x._pai === c.id && c.pai !== c.id), setParent() {}, getAnimation: mudo, getTextureAnimation: () => ({ ...mudo(), frameCount: c.quadros || 1, setFrame: (q) => { o._quadro = Math.max(0, Math.floor(n(q))); }, getFrame: () => o._quadro ?? 0, pause: () => { o._quadro ??= 0; }, stop: () => { o._quadro = 0; }, play: () => { o._quadro = null; }, isPlaying: () => o._quadro === null }), getAnimationLayer: mudo, getAnimationLayerCount: () => 0, getVideoTexture: mudo, getEffect: () => ({ visible: true, getMaterial: () => ({}), getMaterialCount: () => 0 }), getEffectCount: () => 0, isObjectLoaded: () => true, getMaterial: () => ({}), getTransformMatrix: () => ({ translation: () => o.origin.copy() }), play: () => { o._toca = true; }, pause() {}, stop: () => { o._toca = false; }, isPlaying: () => o._toca !== false, emitParticles() {}, on() {} };
    // O roteiro costuma mexer no mesmo vetor e dar para varias camadas: cada uma guarda a sua copia.
    for (const k of ["origin", "scale", "angles", "color", "parallaxDepth"]) { let v = o[k]; const T = v.constructor; Object.defineProperty(o, k, { enumerable: true, get: () => v, set: (x) => { v = new T(x ?? 0); } }); }
    return o;
  }
  const lustro = (v, a = 0, b = 1) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a || 1))); return t * t * (3 - 2 * t); };
  const mods = {
    WEMath: { smoothStep: (a, b, v) => lustro(v, a, b), mix: (a, b, t) => a + (b - a) * t, lerp: (a, b, t) => a + (b - a) * t, clamp: (v, a, b) => Math.min(b, Math.max(a, v)), deg2rad: Math.PI / 180, rad2deg: 180 / Math.PI },
    WEColor: { normalizeColor: (c) => new Vec3(c).divide(255), expandColor: (c) => new Vec3(c).multiply(255),
      rgb2hsv(c) { const M = Math.max(c.x, c.y, c.z), d = M - Math.min(c.x, c.y, c.z); let h = 0; if (d) h = M === c.x ? ((c.y - c.z) / d + 6) % 6 : M === c.y ? (c.z - c.x) / d + 2 : (c.x - c.y) / d + 4; return new Vec3(h / 6, M ? d / M : 0, M); },
      hsv2rgb(c) { const f = (k) => { const q = (k + c.x * 6) % 6; return c.z - c.z * c.y * Math.max(0, Math.min(q, 4 - q, 1)); }; return new Vec3(f(5), f(3), f(1)); } },
    WEVector: { angleVector2: (a) => new Vec2(Math.cos((a * Math.PI) / 180), Math.sin((a * Math.PI) / 180)), vectorAngle2: (v) => (Math.atan2(v.y, v.x) * 180) / Math.PI },
  };
  let props = {};
  const createScriptProperties = () => { const p = {}, q = new Proxy({}, { get: (_, k) => (k === "finish" ? () => p : (o) => { if (o && o.name) { const v = o.name in props ? props[o.name] : o.value; p[o.name] = k === "addColor" ? new Vec3(v) : v; } return q; }) }); return q; };
  const saidas = ["update", "init", "applyUserProperties", "mediaPlaybackChanged", "mediaPropertiesChanged", "mediaThumbnailChanged", "mediaTimelineChanged", "resizeScreen", "cursorMove"];
  const console = { log() {}, error() {}, warn() {}, info() {} };
  const localStorage = { LOCATION_GLOBAL: 0, LOCATION_SCREEN: 1, get: (k) => guarda[k], set: (k, v) => (guarda[k] = v), delete: (k) => delete guarda[k], remove: (k) => delete guarda[k], clear() {} };
  Object.assign(globalThis, { Vec2, Vec3, Vec4, engine, input, thisScene, shared: {}, console, localStorage, createScriptProperties, setTimeout: engine.setTimeout, setInterval: engine.setInterval, clearTimeout: (f) => f && f(), clearInterval: (f) => f && f(), WEMath: mods.WEMath, WEColor: mods.WEColor, WEVector: mods.WEVector,
    MediaPlaybackEvent: { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 }, MediaPropertiesEvent: {}, CursorEvent: {} });
  const tentar = (r, f) => { if (r.morto) return undefined; quem = r.de; try { return f(); } catch (e) { if (++r.erros > 2) { r.morto = true; avisos.push(`${r.campo}: ${e && e.message ? e.message : e}`); } return undefined; } };
  // Quadros-chave que um roteiro comanda: tocar, parar, voltar.
  const animar = (a) => {
    if (!a || !a.c0) return null;
    const q = a.options || {}, s = { rate: 1, fps: q.fps || 30, frameCount: q.length || 1, name: q.name || "", _q: 0, _anda: !q.startpaused, _fim: [] };
    s.duration = s.frameCount / s.fps;
    s.play = () => { if (q.mode === "single" && s._q >= s.frameCount) s._q = 0; s._anda = true; }; s.pause = () => { s._anda = false; }; s.stop = () => { s._anda = false; s._q = 0; };
    s.isPlaying = () => s._anda; s.getFrame = () => s._q; s.setFrame = (f) => { s._q = n(f); }; s.setBlend = s.join = () => {}; s.addEndedCallback = (f) => s._fim.push(f);
    const trilho = (k, t) => { if (t <= k[0].frame) return k[0].value; for (let i = 1; i < k.length; i++) { const x = k[i - 1], y = k[i]; if (t <= y.frame) { const p = (t - x.frame) / (y.frame - x.frame || 1), u = 1 - p, d = (h) => (h && h.enabled ? n(h.y) : 0); return x.value * u * u * u + 3 * (x.value + d(x.front)) * u * u * p + 3 * (y.value + d(y.back)) * u * p * p + y.value * p * p * p; } } return k[k.length - 1].value; };
    s._andar = (dt) => { if (s._anda) { s._q += dt * s.fps * s.rate; if (q.mode === "single" && s._q >= s.frameCount) { s._q = s.frameCount; s._anda = false; for (const f of s._fim) f(); } } const L = s.frameCount, t = q.mode === "single" ? s._q : q.mode === "mirror" ? (s._q % (2 * L) > L ? 2 * L - (s._q % (2 * L)) : s._q % (2 * L)) : s._q % L; return ["c0", "c1", "c2", "c3"].filter((c) => a[c]).map((c) => trilho(a[c], t)); };
    s._soma = !!a.relative;
    return s;
  };
  // O dono do valor: a camada, ou o efeito, que tambem se esconde e se anima.
  const dono = (r) => { const anima = (q) => (q === undefined && r.anim) || r.camada.getAnimation(q); return r.num == null ? new Proxy(r.camada, { get: (c, k) => (k === "getAnimation" ? anima : c[k]) }) : { getAnimation: anima, get visible() { return !!r.valor; }, set visible(v) { if (r.campo === "visible") r.valor = v; } }; };
  const vetor = (v) => (Array.isArray(v) ? (v.length === 1 ? v[0] : v.length === 2 ? new Vec2(...v) : v.length === 3 ? new Vec3(...v) : new Vec4(...v)) : v);
  const solto = (v) => (typeof v === "object" && v ? [v.x, v.y, v.z, v.w].filter((x) => x !== undefined) : typeof v === "boolean" ? [+v] : [n(v)]);
  let fotos = [];
  // So olha quem um roteiro alcancou ate agora: comparar tudo a cada quadro pesaria mais que o desenho.
  const campos = Object.keys(mexe);
  const mudou = (c, a, k, j) => { const x = c[k]; if (mexe[k] !== 3) { if (a[j] === x) return false; a[j] = x; return true; } const g = a[j]; if (!x || typeof x !== "object") { c[k] = new Vec3(x ?? 0); return mudou(c, a, k, j); } if (g[0] === x.x && g[1] === x.y && g[2] === x.z) return false; g[0] = x.x; g[1] = x.y; g[2] = x.z; return true; };

  globalThis.__comecar = (t) => { const d = JSON.parse(t); for (const c of d.camadas) { const o = nova(c); camadas.push(o); ordem.push(o); } engine.canvasSize = new Vec2(...d.tela); engine.screenResolution = new Vec2(...d.pontos); engine.userProperties = d.opcoes;
    for (const q of d.roteiros) {
      const r = { campo: q.campo, camada: camadas[q.camada], num: q.num, valor: vetor(q.valor), anim: animar(q.anim), erros: 0, morto: false, s: {}, de: (/__workshopId\s*=\s*['"](\d+)/.exec(q.codigo) || [])[1] || "" };
      if (r.anim) r.base = solto(valor(r));
      const texto = q.codigo.replace(/^\s*import\s+\*\s+as\s+(\w+)\s+from\s+['"](\w+)['"];?/gm, "const $1 = __mods.$2;").replace(/^\s*import\s+(\{[^}]*\})\s+from\s+['"](\w+)['"];?/gm, "const $1 = __mods.$2;").replace(/^\s*import\s.*$/gm, "").replace(/(^|[;}\s])export\s+(default\s+)?(?=(function|let|var|const|class|async)\b)/g, "$1");
      props = q.props || {};
      try { r.s = new Function("thisLayer", "thisObject", "__mods", `${texto}\n;return {${saidas.map((k) => `${k}: typeof ${k} === "undefined" ? undefined : ${k}`).join(",")}}`)(r.camada, dono(r), mods); } catch (e) { r.morto = true; avisos.push(`${r.campo}: ${e.message}`); }
      roteiros.push(r);
    }
    for (const r of roteiros) if (r.s.init) { const v = tentar(r, () => r.s.init(valor(r))); if (v !== undefined) guardar(r, v); }
    for (const r of roteiros) if (r.s.applyUserProperties) tentar(r, () => r.s.applyUserProperties(engine.userProperties));
    for (const r of roteiros) if (r.s.mediaPlaybackChanged) tentar(r, () => r.s.mediaPlaybackChanged({ state: 0 }));
    fotos = camadas.map(() => null);
  };
  const valor = (r) => { const v = r.num == null ? r.camada[r.campo] : r.valor; return typeof v === "object" && v ? v.copy() : v; };
  const guardar = (r, v) => { if (r.num == null) r.camada[r.campo] = mexe[r.campo] === 3 ? new Vec3(v) : v; else r.valor = v; };
  const conta = (nome, e) => { for (const r of roteiros) if (r.s[nome]) tentar(r, () => r.s[nome](e)); };
  globalThis.__midia = (t) => {
    const m = JSON.parse(t);
    conta("mediaPlaybackChanged", { state: m.estado });
    conta("mediaPropertiesChanged", { title: m.titulo, artist: m.artista, subTitle: "", albumTitle: m.album, albumArtist: m.artista, genres: "", contentType: "music" });
    if (m.capa !== null) { const c = (m.capa || []).map((x) => new Vec3(x)), z = () => new Vec3(0, 0, 0); conta("mediaThumbnailChanged", { hasThumbnail: c.length > 0, primaryColor: c[0] || z(), secondaryColor: c[1] || z(), tertiaryColor: c[2] || z(), textColor: c[3] || z(), highContrastColor: c[4] || z() }); }
    conta("mediaTimelineChanged", { position: m.posicao, duration: m.duracao });
  };
  globalThis.__criadas = () => JSON.stringify({ novas: criadas.map((c) => ({ ...c, origin: undefined, scale: undefined, angles: undefined, color: undefined })), ordem: ordem.map((o) => camadas.indexOf(o)) });
  let onde = null;
  globalThis.__quadro = (dt, t, mx, my, wx, wy, som) => {
    engine.frametime = dt; engine.runtime = t; engine.timeOfDay = seg(); input.cursorScreenPosition = new Vec2(mx, my); input.cursorWorldPosition = new Vec3(wx, wy, 0);
    if (som) for (const s of sons) { const p = 64 / s.q; for (let i = 0; i < s.q; i++) { let a = 0, b = 0; for (let k = 0; k < p; k++) { a += som[i * p + k]; b += som[64 + i * p + k]; } s.left[i] = a / p; s.right[i] = b / p; s.average[i] = (a + b) / 2 / p; } }
    if (onde && (onde[0] !== mx || onde[1] !== my)) conta("cursorMove", { worldPosition: input.cursorWorldPosition.copy(), screenPosition: input.cursorScreenPosition.copy() });
    onde = [mx, my];
    for (const r of [...relogios]) if (r.em <= t) { if (r.cada) r.em = t + r.cada; else relogios.delete(r); try { r.f(); } catch {} }
    const v = [], c = [];
    for (const r of roteiros) {
      if (r.anim) { const x = r.anim._andar(dt); guardar(r, vetor(r.anim._soma ? r.base.map((b, i) => b + n(x[i])) : r.base.map((b, i) => x[i] ?? b))); }
      if (r.s.update) { const x = tentar(r, () => r.s.update(valor(r))); if (x !== undefined && x !== null) guardar(r, x); }
      if (r.num != null) v.push([r.num, solto(r.valor)]);
    }
    for (let i = 0; i < camadas.length; i++) { const q = camadas[i], a = (fotos[i] ??= campos.map((k) => (mexe[k] === 3 ? [NaN, NaN, NaN] : undefined))); for (let j = 0; j < campos.length; j++) { const k = campos[j]; if (mudou(q, a, k, j)) { const x = q[k]; c.push([i, k, k === "text" ? String(x) : k === "visible" || k === "_toca" ? !!x : solto(x)]); } } }
    return JSON.stringify({ v, c, a: avisos.splice(0) });
  };
})();
