// O que os roteiros das cenas esperam encontrar. Eles so mexem na propria cena: nao ha disco, rede nem janela aqui.
(() => {
  const n = (v) => +v || 0;
  const ler = (a) => (Array.isArray(a) ? a : typeof a === "string" ? a.trim().split(/[\s,]+/).map(Number) : a && typeof a === "object" ? [a.x, a.y, a.z, a.w] : [a, a, a, a]);
  class Vec2 {
    constructor(x, y) { if (y === undefined && typeof x !== "number") { const v = ler(x); this.x = n(v[0]); this.y = n(v[1]); } else if (y === undefined) { this.x = x; this.y = x; } else { this.x = n(x); this.y = n(y); } }
    add(o) { if (typeof o === "number") return new Vec2(this.x + o, this.y + o); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(this.x + o.x, this.y + o.y); } subtract(o) { if (typeof o === "number") return new Vec2(this.x - o, this.y - o); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(this.x - o.x, this.y - o.y); } multiply(o) { if (typeof o === "number") return new Vec2(this.x * o, this.y * o); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(this.x * o.x, this.y * o.y); } divide(o) { if (typeof o === "number") return new Vec2(this.x / o, this.y / o); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(this.x / o.x, this.y / o.y); }
    min(o) { if (typeof o === "number") return new Vec2(Math.min(this.x, o), Math.min(this.y, o)); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(Math.min(this.x, o.x), Math.min(this.y, o.y)); } max(o) { if (typeof o === "number") return new Vec2(Math.max(this.x, o), Math.max(this.y, o)); if (!(o instanceof Vec2)) o = new Vec2(o); return new Vec2(Math.max(this.x, o.x), Math.max(this.y, o.y)); }
    mix(o, t) { const b = new Vec2(o); return new Vec2(this.x + (b.x - this.x) * t, this.y + (b.y - this.y) * t); } copy() { const r = Object.create(Vec2.prototype); r.x = this.x; r.y = this.y; return r; }
    abs() { return new Vec2(Math.abs(this.x), Math.abs(this.y)); } floor() { return new Vec2(Math.floor(this.x), Math.floor(this.y)); } ceil() { return new Vec2(Math.ceil(this.x), Math.ceil(this.y)); } round() { return new Vec2(Math.round(this.x), Math.round(this.y)); }
    dot(o) { if (!(o instanceof Vec2)) o = new Vec2(o); return this.x * o.x + this.y * o.y; } lengthSqr() { return this.x * this.x + this.y * this.y; } length() { return Math.sqrt(this.lengthSqr()); } normalize() { return this.divide(this.length() || 1); } distance(o) { return this.subtract(o).length(); } reflect(o) { return this.subtract(new Vec2(o).multiply(2 * this.dot(o))); }
    equals(o) { const b = new Vec2(o); return this.x === b.x && this.y === b.y; } toString() { return `${this.x} ${this.y}`; }
    perpendicular() { return new Vec2(this.y, -this.x); }
    get r() { return this.x; } set r(v) { this.x = v; }    get g() { return this.y; } set g(v) { this.y = v; }
  }
  class Vec3 {
    constructor(x, y, z) { if (y === undefined && typeof x !== "number") { const v = ler(x); this.x = n(v[0]); this.y = n(v[1]); this.z = n(v[2]); } else if (y === undefined) { this.x = x; this.y = x; this.z = x; } else { this.x = n(x); this.y = n(y); this.z = n(z); } }
    add(o) { if (typeof o === "number") return new Vec3(this.x + o, this.y + o, this.z + o); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(this.x + o.x, this.y + o.y, this.z + o.z); } subtract(o) { if (typeof o === "number") return new Vec3(this.x - o, this.y - o, this.z - o); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(this.x - o.x, this.y - o.y, this.z - o.z); } multiply(o) { if (typeof o === "number") return new Vec3(this.x * o, this.y * o, this.z * o); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(this.x * o.x, this.y * o.y, this.z * o.z); } divide(o) { if (typeof o === "number") return new Vec3(this.x / o, this.y / o, this.z / o); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(this.x / o.x, this.y / o.y, this.z / o.z); }
    min(o) { if (typeof o === "number") return new Vec3(Math.min(this.x, o), Math.min(this.y, o), Math.min(this.z, o)); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(Math.min(this.x, o.x), Math.min(this.y, o.y), Math.min(this.z, o.z)); } max(o) { if (typeof o === "number") return new Vec3(Math.max(this.x, o), Math.max(this.y, o), Math.max(this.z, o)); if (!(o instanceof Vec3)) o = new Vec3(o); return new Vec3(Math.max(this.x, o.x), Math.max(this.y, o.y), Math.max(this.z, o.z)); }
    mix(o, t) { const b = new Vec3(o); return new Vec3(this.x + (b.x - this.x) * t, this.y + (b.y - this.y) * t, this.z + (b.z - this.z) * t); } copy() { const r = Object.create(Vec3.prototype); r.x = this.x; r.y = this.y; r.z = this.z; return r; }
    abs() { return new Vec3(Math.abs(this.x), Math.abs(this.y), Math.abs(this.z)); } floor() { return new Vec3(Math.floor(this.x), Math.floor(this.y), Math.floor(this.z)); } ceil() { return new Vec3(Math.ceil(this.x), Math.ceil(this.y), Math.ceil(this.z)); } round() { return new Vec3(Math.round(this.x), Math.round(this.y), Math.round(this.z)); }
    dot(o) { if (!(o instanceof Vec3)) o = new Vec3(o); return this.x * o.x + this.y * o.y + this.z * o.z; } lengthSqr() { return this.x * this.x + this.y * this.y + this.z * this.z; } length() { return Math.sqrt(this.lengthSqr()); } normalize() { return this.divide(this.length() || 1); } distance(o) { return this.subtract(o).length(); } reflect(o) { return this.subtract(new Vec3(o).multiply(2 * this.dot(o))); }
    equals(o) { const b = new Vec3(o); return this.x === b.x && this.y === b.y && this.z === b.z; } toString() { return `${this.x} ${this.y} ${this.z}`; }
    cross(o) { return new Vec3(this.y * o.z - this.z * o.y, this.z * o.x - this.x * o.z, this.x * o.y - this.y * o.x); }
    get r() { return this.x; } set r(v) { this.x = v; }    get g() { return this.y; } set g(v) { this.y = v; }    get b() { return this.z; } set b(v) { this.z = v; }
  }
  class Vec4 {
    constructor(x, y, z, w) { if (y === undefined && typeof x !== "number") { const v = ler(x); this.x = n(v[0]); this.y = n(v[1]); this.z = n(v[2]); this.w = n(v[3]); } else if (y === undefined) { this.x = x; this.y = x; this.z = x; this.w = x; } else { this.x = n(x); this.y = n(y); this.z = n(z); this.w = n(w); } }
    add(o) { if (typeof o === "number") return new Vec4(this.x + o, this.y + o, this.z + o, this.w + o); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(this.x + o.x, this.y + o.y, this.z + o.z, this.w + o.w); } subtract(o) { if (typeof o === "number") return new Vec4(this.x - o, this.y - o, this.z - o, this.w - o); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(this.x - o.x, this.y - o.y, this.z - o.z, this.w - o.w); } multiply(o) { if (typeof o === "number") return new Vec4(this.x * o, this.y * o, this.z * o, this.w * o); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(this.x * o.x, this.y * o.y, this.z * o.z, this.w * o.w); } divide(o) { if (typeof o === "number") return new Vec4(this.x / o, this.y / o, this.z / o, this.w / o); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(this.x / o.x, this.y / o.y, this.z / o.z, this.w / o.w); }
    min(o) { if (typeof o === "number") return new Vec4(Math.min(this.x, o), Math.min(this.y, o), Math.min(this.z, o), Math.min(this.w, o)); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(Math.min(this.x, o.x), Math.min(this.y, o.y), Math.min(this.z, o.z), Math.min(this.w, o.w)); } max(o) { if (typeof o === "number") return new Vec4(Math.max(this.x, o), Math.max(this.y, o), Math.max(this.z, o), Math.max(this.w, o)); if (!(o instanceof Vec4)) o = new Vec4(o); return new Vec4(Math.max(this.x, o.x), Math.max(this.y, o.y), Math.max(this.z, o.z), Math.max(this.w, o.w)); }
    mix(o, t) { const b = new Vec4(o); return new Vec4(this.x + (b.x - this.x) * t, this.y + (b.y - this.y) * t, this.z + (b.z - this.z) * t, this.w + (b.w - this.w) * t); } copy() { const r = Object.create(Vec4.prototype); r.x = this.x; r.y = this.y; r.z = this.z; r.w = this.w; return r; }
    abs() { return new Vec4(Math.abs(this.x), Math.abs(this.y), Math.abs(this.z), Math.abs(this.w)); } floor() { return new Vec4(Math.floor(this.x), Math.floor(this.y), Math.floor(this.z), Math.floor(this.w)); } ceil() { return new Vec4(Math.ceil(this.x), Math.ceil(this.y), Math.ceil(this.z), Math.ceil(this.w)); } round() { return new Vec4(Math.round(this.x), Math.round(this.y), Math.round(this.z), Math.round(this.w)); }
    dot(o) { if (!(o instanceof Vec4)) o = new Vec4(o); return this.x * o.x + this.y * o.y + this.z * o.z + this.w * o.w; } lengthSqr() { return this.x * this.x + this.y * this.y + this.z * this.z + this.w * this.w; } length() { return Math.sqrt(this.lengthSqr()); } normalize() { return this.divide(this.length() || 1); } distance(o) { return this.subtract(o).length(); } reflect(o) { return this.subtract(new Vec4(o).multiply(2 * this.dot(o))); }
    equals(o) { const b = new Vec4(o); return this.x === b.x && this.y === b.y && this.z === b.z && this.w === b.w; } toString() { return `${this.x} ${this.y} ${this.z} ${this.w}`; }
    get r() { return this.x; } set r(v) { this.x = v; }    get g() { return this.y; } set g(v) { this.y = v; }    get b() { return this.z; } set b(v) { this.z = v; }    get a() { return this.w; } set a(v) { this.w = v; }
  }
  // As matrizes que os roteiros usam: os numeros vao coluna por coluna. N e o lado.
  const matriz = (N, dois) => class M {
    constructor(v) { const q = Array.isArray(v) || ArrayBuffer.isView(v) ? v : v && v.m; this.m = q ? Array.from(q) : Array.from({ length: N * N }, (_, i) => (i % (N + 1) ? 0 : 1)); }
    static identity() { return new M(); } static fromTranslation(v) { return new M().translation(v); }
    static fromScale(v) { const r = new M(), e = typeof v === "number" ? [v, v, v] : [v.x, v.y, v.z ?? 1]; for (let i = 0; i < (dois ? 2 : 3); i++) r.m[i * (N + 1)] = e[i]; return r; }
    static fromEuler(v) { const g = (a) => { const q = (a || 0) * Math.PI / 180; return [Math.cos(q), Math.sin(q)]; }, [a, b] = g(v.x), [c, d] = g(v.y), [e, f] = g(v.z), r = new M(), x = [[c * e, c * f, -d], [b * d * e - a * f, b * d * f + a * e, b * c], [a * d * e + b * f, a * d * f - b * e, a * c]]; for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r.m[i * N + j] = x[i][j]; return r; }
    static fromRotation(a, eixo) { if (dois || eixo === undefined) return M.fromEuler({ x: 0, y: 0, z: typeof a === "number" ? a : a.z }); const q = a * Math.PI / 180, c = Math.cos(q), s = Math.sin(q), u = new Vec3(eixo).normalize(), { x, y, z } = u, k = 1 - c, r = new M(), w = [[x * x * k + c, x * y * k + z * s, x * z * k - y * s], [x * y * k - z * s, y * y * k + c, y * z * k + x * s], [x * z * k + y * s, y * z * k - x * s, z * z * k + c]]; for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r.m[i * N + j] = w[i][j]; return r; }
    static fromBasis(a, b, c) { const r = new M(); [a, b, c].forEach((v, i) => { if (v) { r.m[i * N] = v.x; r.m[i * N + 1] = v.y; r.m[i * N + 2] = v.z ?? r.m[i * N + 2]; } }); return r; }
    static fromMat4(o) { const r = new M(); for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r.m[i * N + j] = o.m[i * 4 + j]; return r; }
    static compose(t, g, e) { return M.fromTranslation(t).multiply(typeof g === "number" ? M.fromRotation(g) : M.fromEuler(g)).multiply(M.fromScale(e ?? 1)); }
    static lookAt(olho, alvo, cima = new Vec3(0, 1, 0)) { const f = new Vec3(olho).subtract(alvo).normalize(), d = new Vec3(cima).cross(f).normalize(), u = f.cross(d); return M.fromBasis(d, u, f).translation(olho); }
    translation(v) { const k = N * (N - 1); if (v === undefined) return dois ? new Vec2(this.m[k], this.m[k + 1]) : new Vec3(this.m[k], this.m[k + 1], this.m[k + 2]); this.m[k] = v.x; this.m[k + 1] = v.y; if (!dois) this.m[k + 2] = v.z ?? 0; return this; }
    right() { return new Vec3(this.m[0], this.m[1], this.m[2]); } up() { return new Vec3(this.m[N], this.m[N + 1], this.m[N + 2]); } forward() { return new Vec3(this.m[2 * N], this.m[2 * N + 1], this.m[2 * N + 2]); }
    angle() { return Math.atan2(this.m[1], this.m[0]) * 180 / Math.PI; }
    add(o) { return new M(this.m.map((x, i) => x + o.m[i])); } subtract(o) { return new M(this.m.map((x, i) => x - o.m[i])); }
    multiply(o) { if (typeof o === "number") return new M(this.m.map((x) => x * o)); if (!o.m) return this.transformPoint(o); const r = new M(); for (let c = 0; c < N; c++) for (let l = 0; l < N; l++) { let q = 0; for (let k = 0; k < N; k++) q += this.m[k * N + l] * o.m[c * N + k]; r.m[c * N + l] = q; } return r; }
    translate(v) { return this.multiply(M.fromTranslation(v)); } rotate(a, e) { return this.multiply(typeof a === "number" ? M.fromRotation(a, e) : M.fromEuler(a)); } scale(v) { return this.multiply(M.fromScale(v)); }
    _leva(v, w) { const m = this.m; return dois ? new Vec2(m[0] * v.x + m[3] * v.y + m[6] * w, m[1] * v.x + m[4] * v.y + m[7] * w) : N === 3 ? new Vec3(m[0] * v.x + m[3] * v.y + m[6] * v.z, m[1] * v.x + m[4] * v.y + m[7] * v.z, m[2] * v.x + m[5] * v.y + m[8] * v.z) : new Vec3(m[0] * v.x + m[4] * v.y + m[8] * (v.z ?? 0) + m[12] * w, m[1] * v.x + m[5] * v.y + m[9] * (v.z ?? 0) + m[13] * w, m[2] * v.x + m[6] * v.y + m[10] * (v.z ?? 0) + m[14] * w); }
    transformPoint(v) { return this._leva(v, 1); } transformDirection(v) { return this._leva(v, 0); }
    transpose() { return new M(this.m.map((_, i) => this.m[(i % N) * N + Math.floor(i / N)])); }
    _resolve() { const a = Array.from({ length: N }, (_, l) => Array.from({ length: 2 * N }, (_, c) => (c < N ? this.m[c * N + l] : c - N === l ? 1 : 0))); let d = 1; for (let i = 0; i < N; i++) { let p = i; for (let l = i + 1; l < N; l++) if (Math.abs(a[l][i]) > Math.abs(a[p][i])) p = l; if (!a[p][i]) return [0, new M()]; if (p !== i) { [a[p], a[i]] = [a[i], a[p]]; d = -d; } const q = a[i][i]; d *= q; a[i] = a[i].map((x) => x / q); for (let l = 0; l < N; l++) if (l !== i) { const k = a[l][i]; if (k) a[l] = a[l].map((x, c) => x - k * a[i][c]); } } return [d, new M(this.m.map((_, i) => a[i % N][N + Math.floor(i / N)]))]; }
    inverse() { return this._resolve()[1]; } determinant() { return this._resolve()[0]; } normalMatrix() { return Mat3.fromMat4(this.inverse().transpose()); }
    extractEuler() { const e = [this.right().length() || 1, this.up().length() || 1, this.forward().length() || 1], m = this.m, g = 180 / Math.PI; return new Vec3(Math.atan2(m[N + 2] / e[1], m[2 * N + 2] / e[2]) * g, Math.asin(Math.max(-1, Math.min(1, -m[2] / e[0]))) * g, Math.atan2(m[1], m[0]) * g); }
    decompose() { return dois ? { translation: this.translation(), rotation: this.angle(), scale: new Vec2(Math.hypot(this.m[0], this.m[1]), Math.hypot(this.m[3], this.m[4])) } : { translation: this.translation(), rotation: this.extractEuler(), scale: new Vec3(this.right().length(), this.up().length(), this.forward().length()) }; }
    copy() { return new M(this.m); } equals(o) { return this.m.every((x, i) => x === o.m[i]); } toString() { return this.m.join(" "); }
  };
  const Mat4 = (globalThis.Mat4 = matriz(4, false)), Mat3 = (globalThis.Mat3 = matriz(3, true));
  // Onde a camada esta no mundo, contando as maes dela.
  const no_mundo = (o) => { let r = null; for (let q = o, k = 0; q && k < 32; q = q.getParent(), k++) { const m = Mat4.compose(q.$origin, q.$angles, q.$scale); r = r ? m.multiply(r) : m; } return r; };
  const guarda = {}, sons = [], camadas = [], ordem = [], criadas = [], roteiros = [], relogios = new Set(), avisos = [];
  const seg = () => { const d = new Date(); return (d.getHours() * 3600 + d.getMinutes() * 60 + d.getSeconds()) / 86400; };
  const esperar = (f, ms, repete) => { const r = { f, em: engine.runtime + n(ms) / 1000, cada: repete ? Math.max(0.001, n(ms) / 1000) : 0 }; relogios.add(r); return () => relogios.delete(r); };
  const engine = { frametime: 0, runtime: 0, timeOfDay: 0, canvasSize: new Vec2(0, 0), screenResolution: new Vec2(0, 0), userProperties: {}, AUDIO_RESOLUTION_16: 16, AUDIO_RESOLUTION_32: 32, AUDIO_RESOLUTION_64: 64,
    getTimeOfDay: seg, isDesktopDevice: () => true, isMobileDevice: () => false, isTabletDevice: () => false, isWallpaper: () => true, isScreensaver: () => false, isRunningInEditor: () => false, isPortrait: () => engine.screenResolution.y > engine.screenResolution.x, isLandscape: () => engine.screenResolution.x >= engine.screenResolution.y,
    registerAudioBuffers(q) { q = [16, 32, 64].includes(q) ? q : 64; const s = { q, left: new Float32Array(q), right: new Float32Array(q), average: new Float32Array(q) }; sons.push(s); return s; }, registerAsset: (a) => a, openUserShortcut: (q) => { if (clicando) atalhos.push(String(q)); }, setTimeout: (f, ms) => esperar(f, ms, false), setInterval: (f, ms) => esperar(f, ms, true) };
  const mudo = () => ({ rate: 1, fps: 30, frameCount: 1, duration: 1, name: "", play() {}, pause() {}, stop() {}, isPlaying: () => false, getFrame: () => 0, setFrame() {}, setBlend() {}, addEndedCallback() {}, join() {} });
  const input = { cursorWorldPosition: new Vec3(0, 0, 0), cursorScreenPosition: new Vec2(0, 0), cursorLeftDown: false };
  const thisScene = { getLayer: (q) => (typeof q === "number" ? ordem[q] : pelo_nome(q)), enumerateLayers: () => [...ordem], getLayerCount: () => ordem.length, getLayerIndex: (q) => ordem.findIndex((c) => c === q || c.name === q), getInitialLayerConfig: () => ({}), createLayer: (q) => {
      // Quem desenha pega a lista assim que os roteiros comecam.
      const c = typeof q === "string" ? { [/^particles\//.test(q) ? "particle" : "image"]: q } : { ...q }, o = nova({ nome: c.name ?? "", id: -1000 - criadas.length, origin: c.origin, scale: c.scale, angles: c.angles, color: c.color, alpha: c.alpha, visible: c.visible, text: c.text });
      // Antes de comecar, todas de uma vez; depois, uma a uma, usando de novo o lugar das que ja sairam.
      const vaga = pronta ? livres.pop() : undefined;
      if (vaga === undefined && camadas.length - iniciais >= 512) return o;
      const j = { ...c, id: o.id, __de: quem };
      nomes = null;
      o.$i = vaga ?? camadas.length;
      if (vaga === undefined) camadas.push(o); else { camadas[vaga].$i = -1; camadas[vaga] = o; fotos[vaga] = null; }
      baguncou = true; ordem.push(o); criadas.push(null);
      if (pronta) { const m = {}; for (const k of ["origin", "scale", "angles", "color"]) m[k] = undefined; tardias.push([vaga ?? camadas.length - 1, { ...j, ...m }]); } else criadas[criadas.length - 1] = j;
      return o;
    }, destroyLayer: (q) => { const o = typeof q === "object" ? q : thisScene.getLayer(q), i = lugar(o); if (!o || i < 0 || o._foi) return; o.visible = false; if (!pronta) return; o._foi = true; baguncou = true; const k = ordem.indexOf(o); if (k >= 0) ordem.splice(k, 1); tardias.push([i, null]); livres.push(i); }, sortLayer: (q, para) => { baguncou = true; const i = thisScene.getLayerIndex(q); if (i >= 0) ordem.splice(Math.max(0, n(para)), 0, ...ordem.splice(i, 1)); }, on() {}, getCameraTransforms: () => ({ eye: new Vec3(0, 0, 1), center: new Vec3(0, 0, 0), up: new Vec3(0, 1, 0), zoom: 1 }), setCameraTransforms() {}, bloom: false, bloomstrength: 0, bloomthreshold: 0, clearcolor: new Vec3(0, 0, 0) };
  let quem = "", pronta = false, iniciais = 0;
  // So abre atalho em resposta a um clique de verdade: um roteiro sozinho nao abre nada.
  let clicando = false;
  const atalhos = [], ordens = [], filmes = {};
  const filme = (o) => {
    const i = () => lugar(o), q = () => (filmes[i()] ??= [0, 0, true]), manda = (x, n = 0) => ordens.push([i(), x, n]);
    let ritmo = 1;
    return { play: () => { q()[2] = true; manda("toca"); }, pause: () => { q()[2] = false; manda("para"); }, stop: () => { q()[2] = false; manda("para"); manda("vai", 0); }, isPlaying: () => q()[2], getCurrentTime: () => q()[0], setCurrentTime: (t) => { q()[0] = n(t); manda("vai", n(t)); }, get duration() { return q()[1]; }, get rate() { return ritmo; }, set rate(v) { ritmo = n(v); manda("ritmo", ritmo); } };
  };
  let baguncou = false;
  const livres = [], tardias = [], toques = [], materiais = [];
  // Cenas grandes procuram centenas de camadas pelo nome a cada quadro.
  let nomes = null;
  const pelo_nome = (q) => {
    if (!nomes) { nomes = new Map(); for (const c of camadas) if (!nomes.has(c.name)) nomes.set(c.name, c); }
    const c = nomes.get(q);
    if (c ? c.name === q : true) return c;
    nomes = null; return camadas.find((c) => c.name === q);
  };
  const lugar = (o) => (o ? o.$i ?? -1 : -1);
  const mexe = { parallaxDepth: 3, _toca: 0, origin: 3, scale: 3, angles: 3, color: 3, alpha: 1, visible: 0, text: 0, _quadro: 0 };
  // Cada campo tem um bit: so se olha no fim do quadro o que alguem leu para mexer ou escreveu.
  const tocadas = [], campo = {}, TODOS = (1 << Object.keys(mexe).length) - 1, toca = (o, b) => { if (!o.$t) tocadas.push(o); o.$t |= b; };
  Object.keys(mexe).forEach((k, i) => {
    const T = k === "parallaxDepth" ? Vec2 : Vec3, d = "$" + k, b = 1 << i;
    // O roteiro costuma mexer no mesmo vetor e dar para varias camadas: cada uma guarda a sua copia.
    Object.defineProperty(campo, k, { enumerable: true, get: mexe[k] === 3 ? function () { if (!(this.$t & b)) toca(this, b); return this[d]; } : function () { return this[d]; }, set: mexe[k] === 3 ? function (x) { if (!(this.$t & b)) toca(this, b); this[d] = x instanceof T ? x.copy() : new T(x ?? 0); } : function (x) { if (!(this.$t & b)) toca(this, b); this[d] = x; } });
  });
  function nova(c) {
    const o = { name: c.nome, id: c.id, _pai: c.pai, origin: new Vec3(c.origin ?? 0), scale: new Vec3(c.scale ?? 1), angles: new Vec3(c.angles ?? 0), color: new Vec3(c.color ?? 1), alpha: c.alpha ?? 1, visible: c.visible ?? true, text: c.text ?? "", size: new Vec2(c.size ?? 0), volume: 1, pointsize: c.pointsize ?? 0, horizontalalign: c.h ?? "center", verticalalign: c.v ?? "center", parallaxDepth: new Vec2(c.fundo ?? 1), _quadro: null, _toca: true,
      getParent: () => camadas.find((x) => x.id === c.pai && c.pai != null), getChildren: () => camadas.filter((x) => x._pai === c.id && c.pai !== c.id), setParent() {}, getAnimation: mudo, getTextureAnimation: () => ({ ...mudo(), frameCount: c.quadros || 1, setFrame: (q) => { o._quadro = Math.max(0, Math.floor(n(q))); }, getFrame: () => o._quadro ?? 0, pause: () => { o._quadro ??= 0; }, stop: () => { o._quadro = 0; }, play: () => { o._quadro = null; }, isPlaying: () => o._quadro === null }), getAnimationLayer: mudo, getAnimationLayerCount: () => 0, getVideoTexture: () => filme(o), getEffect: (q) => efeito(o, c, q), getEffectCount: () => (c.efeitos || []).length, isObjectLoaded: () => true, getMaterial: () => material(o, -1, 0, {}), getTransformMatrix: () => no_mundo(o), rotateObjectSpace: (g) => { o.angles = Mat4.fromEuler(o.angles).multiply(Mat4.fromEuler(g)).extractEuler(); }, play: () => { o._toca = true; if (c.som) toques.push([lugar(o), true]); }, pause: () => { if (c.som) toques.push([lugar(o), false]); }, stop: () => { o._toca = false; if (c.som) toques.push([lugar(o), false]); }, isPlaying: () => o._toca !== false, emitParticles() {}, on() {} };
    // Os campos que o desenho usa ficam por baixo, e passar por eles avisa que a camada pode ter mudado.
    for (const k in mexe) { o["$" + k] = o[k]; delete o[k]; }
    Object.setPrototypeOf(o, campo); toca(o, TODOS);
    return o;
  }
  // O que um roteiro escreve num material vai direto para o valor do shader com aquele nome.
  const material = (o, e, m, agora) => new Proxy(agora, { set: (t, k, v) => { t[k] = v; materiais.push([lugar(o), e, m, String(k), solto(v)]); return true; }, get: (t, k) => { const v = t[k]; return Array.isArray(v) ? vetor(v) : v; } });
  const efeito = (o, c, q) => {
    const l = c.efeitos || [], i = typeof q === "number" ? q : l.findIndex((e) => e.nome === q || (e.arquivo || "").split("/").slice(-2)[0] === q), e = l[i];
    if (!e) return null;
    return (e._o ??= { name: e.nome, get visible() { return e.visivel; }, set visible(v) { e.visivel = !!v; materiais.push([lugar(o), i, -1, "visible", [+!!v]]); }, getMaterialCount: () => e.passes.length, getMaterial: (m = 0) => (e.passes[m] ? (e.passes[m]._o ??= material(o, i, m, e.passes[m])) : null) });
  };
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
  const saidas = ["update", "init", "applyUserProperties", "mediaPlaybackChanged", "mediaPropertiesChanged", "mediaThumbnailChanged", "mediaTimelineChanged", "resizeScreen", "cursorMove", "cursorEnter", "cursorLeave", "cursorDown", "cursorUp", "cursorClick"];
  const console = { log() {}, error() {}, warn() {}, info() {} };
  const localStorage = { LOCATION_GLOBAL: 0, LOCATION_SCREEN: 1, get: (k) => guarda[k], set: (k, v) => (guarda[k] = v), delete: (k) => delete guarda[k], remove: (k) => delete guarda[k], clear() { for (const k in guarda) delete guarda[k]; } };
  Object.assign(globalThis, { Vec2, Vec3, Vec4, engine, input, thisScene, shared: {}, console, localStorage, createScriptProperties, setTimeout: engine.setTimeout, setInterval: engine.setInterval, clearTimeout: (f) => f && f(), clearInterval: (f) => f && f(), WEMath: mods.WEMath, WEColor: mods.WEColor, WEVector: mods.WEVector,
    MediaPlaybackEvent: { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 }, MediaPropertiesEvent: {}, CursorEvent: {} });
  const tentar = (r, f) => { if (r.morto) return undefined; quem = r.de; try { const v = f(); r.erros = 0; return v; } catch (e) { if (++r.erros > 90) { r.morto = true; avisos.push(`${r.campo} de ${r.camada.name}: ${e && e.message ? e.message : e}`); } return undefined; } };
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
  const dono = (r) => {
    const i = r.efeito ?? -1, l = i >= 0 ? r.camada.getEffect(i) : null; const anima = (q) => (q === undefined && r.anim) || r.camada.getAnimation(q); return r.num == null ? new Proxy(r.camada, { get: (c, k) => (k === "getAnimation" ? anima : c[k]) }) : { getAnimation: anima, getMaterial: (m) => l && l.getMaterial(m), getMaterialCount: () => (l ? l.getMaterialCount() : 0), get visible() { return !!r.valor; }, set visible(v) { if (r.campo === "visible") r.valor = v; } }; };
  const vetor = (v) => (Array.isArray(v) ? (v.length === 1 ? v[0] : v.length === 2 ? new Vec2(...v) : v.length === 3 ? new Vec3(...v) : new Vec4(...v)) : v);
  const solto = (v) => (typeof v === "object" && v ? [v.x, v.y, v.z, v.w].filter((x) => x !== undefined) : typeof v === "boolean" ? [+v] : [n(v)]);
  let fotos = [];
  // So olha quem um roteiro alcancou ate agora: comparar tudo a cada quadro pesaria mais que o desenho.
  const campos = Object.keys(mexe);
  // Os numeros saem por uma tabela, sem virar texto: numa cena grande sao centenas de mudancas por quadro.
  // Cada linha: quem, qual campo (ou, negativo, quantos valores de um efeito), e ate quatro numeros. A primeira casa conta as linhas.
  const CABE = 4096, saida = (globalThis.__saida = new Float32Array(1 + CABE * 6));
  let linhas = 0;
  const por = (quem, que, a, b, c, d) => { if (linhas >= CABE) return false; const k = 1 + linhas++ * 6; saida[k] = quem; saida[k + 1] = que; saida[k + 2] = a; saida[k + 3] = b; saida[k + 4] = c; saida[k + 5] = d; return true; };
  const mudou = (c, a, k, j) => { const x = c["$" + k]; if (mexe[k] !== 3) { if (a[j] === x) return false; a[j] = x; return true; } const g = a[j]; if (!x || typeof x !== "object") { c[k] = new Vec3(x ?? 0); return mudou(c, a, k, j); } if (g[0] === x.x && g[1] === x.y && g[2] === x.z) return false; g[0] = x.x; g[1] = x.y; g[2] = x.z; return true; };

  globalThis.__comecar = (t) => { const d = JSON.parse(t); Object.assign(guarda, d.lembra || {}); salvo = JSON.stringify(guarda); for (const c of d.camadas) { const o = nova(c); o.$i = camadas.length; camadas.push(o); ordem.push(o); } engine.canvasSize = new Vec2(...d.tela); engine.screenResolution = new Vec2(...d.pontos); engine.userProperties = d.opcoes;
    // O que ninguem mexer fica com o desenho: avisar tudo no comeco pararia os quadros-chave de quem nao tem roteiro.
    fotos = camadas.map((o) => campos.map((k) => { const x = o["$" + k]; return mexe[k] === 3 ? [x?.x, x?.y, x?.z] : x; }));
    for (const o of tocadas.splice(0)) o.$t = 0;
    // O jeito antigo de pegar o pedaco achado (RegExp.$1), que muito relogio usa e este motor nao tem. So liga para quem pede: deixa as buscas mais lentas.
    if (d.roteiros.some((q) => /RegExp\s*(\.\s*(\$|lastMatch)|\[)/.test(q.codigo))) {
      const exec = RegExp.prototype.exec; let achou = [];
      RegExp.prototype.exec = function (t) { const r = exec.call(this, t); if (r) achou = r; return r; };
      for (let i = 1; i < 10; i++) Object.defineProperty(RegExp, "$" + i, { configurable: true, get: () => achou[i] ?? "" });
      for (const k of ["$&", "lastMatch"]) Object.defineProperty(RegExp, k, { configurable: true, get: () => achou[0] ?? "" });
    }
    for (const q of d.roteiros) {
      const r = { campo: q.campo, camada: camadas[q.camada], num: q.num, efeito: q.efeito, valor: vetor(q.valor), anim: animar(q.anim), erros: 0, morto: false, s: {}, de: (/__workshopId\s*=\s*['"](\d+)/.exec(q.codigo) || [])[1] || "" };
      if (r.anim) r.base = solto(valor(r));
      const texto = q.codigo.replace(/(^|[;}])\s*import\s*\*\s*as\s+([\w$]+)\s+from\s*['"](\w+)['"];?/gm, "$1const $2 = __mods.$3;").replace(/(^|[;}])\s*import\s*(\{[^}]*\})\s*from\s*['"](\w+)['"];?/gm, "$1const $2 = __mods.$3;").replace(/^\s*import\s.*$/gm, "").replace(/(^|[;}\s])export\s+(default\s+)?(?=(function|let|var|const|class|async)\b)/g, "$1");
      props = q.props || {};
      try { r.s = new Function("thisLayer", "thisObject", "__mods", `${texto}\n;return {${saidas.map((k) => `${k}: typeof ${k} === "undefined" ? undefined : ${k}`).join(",")}}`)(r.camada, dono(r), mods); } catch (e) { r.morto = true; avisos.push(`${r.campo}: ${e.message}`); }
      roteiros.push(r);
    }
    for (const r of roteiros) if (r.s.init) { const v = tentar(r, () => r.s.init(valor(r))); if (v !== undefined) guardar(r, v); }
    for (const r of roteiros) if (r.s.applyUserProperties) tentar(r, () => r.s.applyUserProperties(engine.userProperties));
    for (const r of roteiros) if (r.s.mediaPlaybackChanged) tentar(r, () => r.s.mediaPlaybackChanged({ state: 0 }));
    baguncou = false; pronta = true; iniciais = camadas.length;
  };
  const valor = (r) => { const v = r.num == null ? r.camada[r.campo in mexe ? "$" + r.campo : r.campo] : r.valor; return typeof v === "object" && v && v.copy ? v.copy() : v; };
  const igual = (a, b) => a === b || (a && b && typeof a === "object" && typeof b === "object" && a.x === b.x && a.y === b.y && a.z === b.z);
  const guardar = (r, v) => { if (r.num == null) { if (r.campo in mexe && igual(r.camada["$" + r.campo], v)) return; } if (r.num == null) r.camada[r.campo] = mexe[r.campo] === 3 ? new Vec3(v) : v; else r.valor = typeof v === "object" && v && !v.copy ? vetor(solto(v)) : v; };
  const conta = (nome, e, so) => { for (const r of roteiros) if (r.s[nome] && (so === undefined || r.camada === so)) tentar(r, () => r.s[nome](e)); };
  // O mouse por cima de uma camada, e os cliques nela. O clique vale se apertou e soltou na mesma.
  let dentro = new Set(), apertou = false, presas = new Set();
  const cursor = (alvos, botao) => {
    const agora = new Set(alvos.map((i) => camadas[i])), e = () => ({ worldPosition: input.cursorWorldPosition.copy(), screenPosition: input.cursorScreenPosition.copy(), button: 0 });
    for (const o of dentro) if (!agora.has(o)) conta("cursorLeave", e(), o);
    for (const o of agora) if (!dentro.has(o)) conta("cursorEnter", e(), o);
    input.cursorLeftDown = botao;
    clicando = true;
    if (botao && !apertou) { presas = agora; for (const o of agora) conta("cursorDown", e(), o); }
    if (!botao && apertou) { for (const o of presas) { conta("cursorUp", e(), o); if (agora.has(o)) conta("cursorClick", e(), o); } presas = new Set(); }
    clicando = false;
    dentro = agora; apertou = botao;
  };
  globalThis.__escutam = () => JSON.stringify([...new Set(roteiros.filter((r) => ["cursorEnter", "cursorLeave", "cursorDown", "cursorUp", "cursorClick"].some((k) => r.s[k])).map((r) => lugar(r.camada)))]);
  globalThis.__midia = (t) => {
    const m = JSON.parse(t);
    conta("mediaPlaybackChanged", { state: m.estado });
    conta("mediaPropertiesChanged", { title: m.titulo, artist: m.artista, subTitle: "", albumTitle: m.album, albumArtist: m.artista, genres: "", contentType: "music" });
    if (m.capa !== null) { const c = (m.capa || []).map((x) => new Vec3(x)), z = () => new Vec3(0, 0, 0); conta("mediaThumbnailChanged", { hasThumbnail: c.length > 0, primaryColor: c[0] || z(), secondaryColor: c[1] || z(), tertiaryColor: c[2] || z(), textColor: c[3] || z(), highContrastColor: c[4] || z() }); }
    conta("mediaTimelineChanged", { position: m.posicao, duration: m.duracao });
  };
  globalThis.__filmes = (t) => { for (const [i, v] of JSON.parse(t)) filmes[i] = v; };
  let salvo = "{}";
  globalThis.__guardado = () => { const t = JSON.stringify(guarda); if (t === salvo) return ""; salvo = t; return t; };
  globalThis.__criadas = () => JSON.stringify({ novas: criadas.map((c) => ({ ...c, origin: undefined, scale: undefined, angles: undefined, color: undefined })), ordem: ordem.map((o) => lugar(o)), materiais: materiais.splice(0) });
  let onde = null;
  globalThis.__quadro = (dt, t, mx, my, wx, wy, som, alvos, botao) => {
    engine.frametime = dt; engine.runtime = t; engine.timeOfDay = seg(); input.cursorScreenPosition = new Vec2(mx, my); input.cursorWorldPosition = new Vec3(wx, wy, 0);
    if (som) for (const s of sons) { const p = 64 / s.q; for (let i = 0; i < s.q; i++) { let a = 0, b = 0; for (let k = 0; k < p; k++) { a += som[i * p + k]; b += som[64 + i * p + k]; } s.left[i] = a / p; s.right[i] = b / p; s.average[i] = (a + b) / 2 / p; } }
    if (onde && (onde[0] !== mx || onde[1] !== my)) conta("cursorMove", { worldPosition: input.cursorWorldPosition.copy(), screenPosition: input.cursorScreenPosition.copy() });
    onde = [mx, my];
    if (alvos !== "") cursor(JSON.parse(alvos), botao);
    for (const r of [...relogios]) if (r.em <= t) { if (r.cada) r.em = t + r.cada; else relogios.delete(r); try { r.f(); } catch {} }
    const v = [], c = [];
    for (const r of roteiros) {
      if (r.anim) { const x = r.anim._andar(dt); guardar(r, vetor(r.anim._soma ? r.base.map((b, i) => b + n(x[i])) : r.base.map((b, i) => x[i] ?? b))); }
      if (r.s.update) { const x = tentar(r, () => r.s.update(valor(r))); if (x !== undefined && x !== null) guardar(r, x); }
      if (r.num != null) { const x = solto(r.valor), y = r.foi; if (!y || x.length !== y.length || x.some((q, i) => q !== y[i])) { r.foi = x; if (x.length > 4 || !por(r.num, -x.length, x[0], x[1], x[2], x[3])) v.push([r.num, x]); } }
    }
    for (const q of tocadas.splice(0)) {
      const m = q.$t, i = q.$i ?? -1; q.$t = 0;
      if (i < 0) continue;
      const a = (fotos[i] ??= campos.map((k) => (mexe[k] === 3 ? [NaN, NaN, NaN] : undefined)));
      for (let j = 0; j < campos.length; j++) { if (!(m & (1 << j))) continue; const k = campos[j]; if (mudou(q, a, k, j)) { const x = q["$" + k]; if (mexe[k] === 3 ? por(i, j, x.x, x.y, x.z, 0) : mexe[k] === 1 && por(i, j, n(x), 0, 0, 0)) continue; c.push([i, k, k === "text" ? String(x) : k === "visible" || k === "_toca" ? !!x : solto(x)]); } }
    }
    const o = baguncou ? ordem.map((x) => lugar(x)) : undefined; baguncou = false;
    saida[0] = linhas; linhas = 0;
    return JSON.stringify({ v, c, a: avisos.splice(0), n: tardias.length ? tardias.splice(0) : undefined, o, s: toques.length ? toques.splice(0) : undefined, m: materiais.length ? materiais.splice(0) : undefined, f: ordens.length ? ordens.splice(0) : undefined, u: atalhos.length ? atalhos.splice(0) : undefined });
  };
})();
