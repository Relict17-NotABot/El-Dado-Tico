// Efectos visuales y sonoros. Solo CSS, DOM y Web Audio: sin librerías ni
// archivos de audio (los sonidos se sintetizan al vuelo).
import type { Sello } from "./logica";

// ---------- Dado ----------

/** Posiciones de los puntos (celdas 1..9 de una cuadrícula 3×3). */
const PUNTOS: Record<number, number[]> = {
  1: [5],
  2: [3, 7],
  3: [3, 5, 7],
  4: [1, 3, 7, 9],
  5: [1, 3, 5, 7, 9],
  6: [1, 3, 4, 6, 7, 9],
};

function pipsHTML(v: number): string {
  const celdas = PUNTOS[v] ?? [];
  return Array.from({ length: 9 }, (_, i) => `<i class="${celdas.includes(i + 1) ? "pip" : ""}"></i>`).join("");
}

/** Giro del cubo que deja la cara `v` al frente. */
const GIRO: Record<number, [number, number]> = {
  1: [0, 0],
  6: [0, 180],
  3: [0, -90],
  4: [0, 90],
  5: [-90, 0],
  2: [90, 0],
};
/** Cara física de cada lado del cubo. */
const LADOS: [string, number][] = [
  ["frente", 1],
  ["atras", 6],
  ["der", 3],
  ["izq", 4],
  ["arriba", 5],
  ["abajo", 2],
];

function cubo(el: HTMLElement): HTMLElement {
  let c = el.querySelector<HTMLElement>(".cubo");
  if (!c) {
    el.innerHTML = `<div class="cubo">${LADOS.map(([lado, v]) => `<div class="cara cara-${lado}">${pipsHTML(v)}</div>`).join("")}</div>`;
    c = el.querySelector<HTMLElement>(".cubo")!;
  }
  return c;
}

let vueltas = 0;

function pintarCara(el: HTMLElement, v: number): void {
  const [x, y] = GIRO[v] ?? [0, 0];
  cubo(el).style.transform = `rotateX(${x - 20}deg) rotateY(${y + 25}deg)`;
}

/**
 * El dado empieza a rodar ya; `aterrizar(v)` lo deja en la cara que confirmó
 * el contrato. Nunca se decide el valor aquí.
 */
function rodar(el: HTMLElement, permitidas: number[]) {
  const c = cubo(el);
  const mesa = el.closest(".mesa");
  mesa?.classList.add("rodando");
  c.style.transition = "none";
  c.classList.add("girando");
  el.dataset.permitidas = permitidas.join(",");
  const tic = window.setInterval(() => sonar("tic"), 140);

  const parar = () => {
    window.clearInterval(tic);
    mesa?.classList.remove("rodando");
    // Congela el giro donde va para que el aterrizaje no dé un salto.
    const actual = getComputedStyle(c).transform;
    c.classList.remove("girando");
    c.style.transform = actual === "none" ? "" : actual;
    void c.offsetWidth;
  };

  return {
    aterrizar(v: number): Promise<void> {
      parar();
      vueltas += 2;
      const [x, y] = GIRO[v] ?? [0, 0];
      c.style.transition = "transform 900ms cubic-bezier(.2,1.4,.4,1)";
      c.style.transform = `rotateX(${x - 20 + 360 * vueltas}deg) rotateY(${y + 25 + 360 * vueltas}deg)`;
      el.classList.remove("aterriza");
      void el.offsetWidth;
      el.classList.add("aterriza");
      return new Promise((ok) =>
        window.setTimeout(() => {
          sonar("golpe");
          ok();
        }, 650),
      );
    },
    cancelar(): void {
      parar();
      c.style.transition = "transform 500ms ease-out";
      c.style.transform = `rotateX(-20deg) rotateY(25deg)`;
    },
  };
}

// ---------- Sonido (Web Audio) ----------

let ctx: AudioContext | null = null;
let sonidoActivo = localStorage.getItem("dado-sonido") !== "no";

function desbloquearAudio(): void {
  if (!ctx) ctx = new AudioContext();
  if (ctx.state === "suspended") void ctx.resume();
}

function alternarSonido(): boolean {
  sonidoActivo = !sonidoActivo;
  localStorage.setItem("dado-sonido", sonidoActivo ? "si" : "no");
  if (sonidoActivo) desbloquearAudio();
  return sonidoActivo;
}

type Onda = OscillatorType;

function nota(frec: number, inicio: number, dur: number, onda: Onda = "triangle", vol = 0.18, hasta?: number): void {
  if (!ctx) return;
  const t = ctx.currentTime + inicio;
  const o = ctx.createOscillator();
  const g = ctx.createGain();
  o.type = onda;
  o.frequency.setValueAtTime(frec, t);
  if (hasta) o.frequency.exponentialRampToValueAtTime(hasta, t + dur);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + 0.01);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  o.connect(g).connect(ctx.destination);
  o.start(t);
  o.stop(t + dur + 0.05);
}

function ruido(inicio: number, dur: number, vol = 0.12): void {
  if (!ctx) return;
  const t = ctx.currentTime + inicio;
  const buf = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * dur), ctx.sampleRate);
  const d = buf.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length);
  const s = ctx.createBufferSource();
  const g = ctx.createGain();
  const f = ctx.createBiquadFilter();
  f.type = "highpass";
  f.frequency.value = 3000;
  g.gain.value = vol;
  s.buffer = buf;
  s.connect(f).connect(g).connect(ctx.destination);
  s.start(t);
}

const DO = 523.25;
const st = (n: number) => DO * Math.pow(2, n / 12);

export type Sonido = "tic" | "golpe" | "clic" | "moneda" | "combo" | "mega" | "mal" | "peligro" | "neutro" | "error" | "fin";

function sonar(s: Sonido): void {
  if (!sonidoActivo || !ctx) return;
  switch (s) {
    case "tic":
      nota(500 + Math.random() * 600, 0, 0.04, "square", 0.05);
      break;
    case "clic":
      nota(900, 0, 0.05, "square", 0.06);
      break;
    case "golpe":
      nota(180, 0, 0.18, "sine", 0.4, 60);
      ruido(0, 0.08, 0.08);
      break;
    case "moneda":
      nota(st(19), 0, 0.06, "square", 0.05);
      nota(st(24), 0.05, 0.09, "square", 0.05);
      break;
    case "neutro":
      nota(st(7), 0, 0.25, "triangle", 0.2);
      nota(st(12), 0.08, 0.3, "triangle", 0.15);
      break;
    case "combo":
      [0, 4, 7, 12].forEach((n, i) => nota(st(n), i * 0.08, 0.25, "triangle", 0.22));
      nota(st(16), 0.34, 0.5, "sine", 0.15);
      ruido(0.32, 0.25, 0.05);
      break;
    case "mega":
      [0, 4, 7, 12, 16, 19, 24].forEach((n, i) => nota(st(n), i * 0.06, 0.22, "square", 0.09));
      [0, 4, 7, 12].forEach((n) => nota(st(n), 0.45, 0.9, "sawtooth", 0.05));
      [24, 28, 31, 36].forEach((n, i) => nota(st(n), 0.5 + i * 0.07, 0.15, "sine", 0.12));
      ruido(0.45, 0.6, 0.07);
      break;
    case "mal":
      nota(st(-5), 0, 0.28, "sawtooth", 0.12, st(-7));
      nota(st(-7), 0.28, 0.28, "sawtooth", 0.12, st(-9));
      nota(st(-9), 0.56, 0.6, "sawtooth", 0.12, st(-17));
      break;
    case "peligro":
      // Sirena: dos tonos que se alternan y un golpe grave.
      nota(90, 0, 0.5, "sine", 0.35, 45);
      for (let i = 0; i < 4; i++) {
        nota(880, i * 0.3, 0.15, "sawtooth", 0.07, 660);
        nota(660, i * 0.3 + 0.15, 0.15, "sawtooth", 0.07, 880);
      }
      break;
    case "error":
      nota(140, 0, 0.12, "square", 0.08);
      nota(110, 0.14, 0.18, "square", 0.08);
      break;
    case "fin":
      [0, 7, 12, 16, 12, 16, 19, 24].forEach((n, i) => nota(st(n), i * 0.11, 0.3, "triangle", 0.18));
      break;
  }
}

// ---------- Celebración ----------

const COLORES = ["#D7352B", "#2E9B5B", "#2B5BB8", "#14285C", "#FBF7EE", "#F7C531"];

function confeti(cantidad: number): void {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const capa = document.createElement("div");
  capa.className = "confeti";
  for (let i = 0; i < cantidad; i++) {
    const p = document.createElement("i");
    const ang = Math.random() * Math.PI * 2;
    const fuerza = 180 + Math.random() * 380;
    p.style.setProperty("--dx", `${Math.cos(ang) * fuerza}px`);
    p.style.setProperty("--dy", `${Math.sin(ang) * fuerza - 220}px`);
    p.style.setProperty("--giro", `${Math.random() * 1080 - 540}deg`);
    p.style.setProperty("--retraso", `${Math.random() * 120}ms`);
    p.style.background = COLORES[i % COLORES.length];
    if (i % 3 === 0) p.style.borderRadius = "50%";
    capa.appendChild(p);
  }
  document.body.appendChild(capa);
  window.setTimeout(() => capa.remove(), 2200);
}

/** Lluvia de monedas desde arriba de la pantalla (jackpot y escalerita). */
function lluviaMonedas(cantidad: number, duracionMs: number): void {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const capa = document.createElement("div");
  capa.className = "lluvia";
  for (let i = 0; i < cantidad; i++) {
    const m = document.createElement("i");
    m.className = "moneda";
    m.textContent = "₡";
    m.style.left = `${Math.random() * 100}vw`;
    m.style.setProperty("--retraso", `${Math.random() * duracionMs * 0.7}ms`);
    m.style.setProperty("--caida", `${1300 + Math.random() * 1400}ms`);
    m.style.setProperty("--giro", `${Math.random() > 0.5 ? 1 : -1}`);
    m.style.setProperty("--tam", `${1.6 + Math.random() * 1.6}rem`);
    capa.appendChild(m);
  }
  document.body.appendChild(capa);
  // Tintineo de monedas mientras caen.
  const golpes = Math.round(duracionMs / 140);
  for (let i = 0; i < golpes; i++) window.setTimeout(() => sonar("moneda"), i * 140 + Math.random() * 60);
  window.setTimeout(() => capa.remove(), duracionMs + 3000);
}

function sacudir(fuerte: boolean): void {
  const b = document.body;
  b.classList.remove("sacudir", "sacudir-fuerte");
  void b.offsetWidth;
  b.classList.add(fuerte ? "sacudir-fuerte" : "sacudir");
  window.setTimeout(() => b.classList.remove("sacudir", "sacudir-fuerte"), 650);
}

function contar(desde: number, hasta: number, durMin = 0): void {
  // Se busca el elemento en cada cuadro: un refresco puede repintar el marcador.
  const el = () => document.getElementById("puntaje");
  if (desde === hasta) return;
  const dur = Math.max(durMin, Math.min(1400, 350 + Math.abs(hasta - desde) * 25));
  const t0 = performance.now();
  let ultimo = desde;
  el()?.classList.add(hasta > desde ? "sube" : "baja");
  const paso = (t: number) => {
    const k = Math.min(1, (t - t0) / dur);
    const v = Math.round(desde + (hasta - desde) * (1 - Math.pow(1 - k, 3)));
    const e = el();
    if (e) e.textContent = String(v);
    if (v !== ultimo) {
      ultimo = v;
      if (hasta > desde) sonar("moneda");
    }
    if (k < 1) requestAnimationFrame(paso);
    else window.setTimeout(() => el()?.classList.remove("sube", "baja"), 300);
  };
  const e = el();
  if (e) e.textContent = String(desde);
  requestAnimationFrame(paso);
}

/** Sello + sonido + contador + confeti/sacudida según el efecto. */
function celebrar(sello: Sello, selloEl: HTMLElement, antes: number, despues: number, finDia: boolean): void {
  selloEl.className = `sello sello-${sello.tono}`;
  selloEl.innerHTML = `<b>${sello.titulo}</b><span>${sello.detalle}</span>`;
  selloEl.hidden = false;
  void selloEl.offsetWidth;
  selloEl.classList.add("estampa");

  const tono = sello.tono === "neutro" ? "neutro" : sello.tono;
  sonar(tono);
  const larga = sello.fiesta === "escalerita";
  if (sello.tono === "mega") {
    confeti(140);
    sacudir(true);
  } else if (sello.tono === "combo") {
    confeti(60);
  } else if (sello.tono === "peligro") {
    sacudir(true);
  } else if (sello.tono === "mal") {
    sacudir(false);
  }
  if (sello.fiesta) {
    lluviaMonedas(larga ? 90 : 55, larga ? 4200 : 2400);
    document.body.classList.add("fiesta");
    window.setTimeout(() => document.body.classList.remove("fiesta"), larga ? 6500 : 3500);
  }
  if (larga) {
    // La escalerita se celebra más: segunda ola de confeti y fanfarria.
    window.setTimeout(() => {
      confeti(120);
      sonar("mega");
    }, 1800);
    window.setTimeout(() => confeti(80), 3600);
  }
  window.setTimeout(() => contar(antes, despues, larga ? 3500 : sello.fiesta ? 2000 : 0), 350);

  if (finDia) {
    window.setTimeout(() => {
      sonar("fin");
      if (despues > 0) confeti(90);
    }, larga ? 4200 : 1600);
  }
  window.setTimeout(() => selloEl.classList.add("se-va"), larga ? 6500 : sello.fiesta ? 4500 : 3200);
}

export const efectos = {
  pipsHTML,
  pintarCara,
  rodar,
  sonar,
  desbloquearAudio,
  alternarSonido,
  celebrar,
};
