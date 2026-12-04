// Lógica pura del frontend (sin DOM ni red): se prueba con Vitest.
import type { Efecto, EstadoDia, Ofertas } from "./contrato";

export const CARAS = [1, 2, 3, 4, 5, 6] as const;
export const INTENTOS_POR_DIA = 5;
const SEGUNDOS_POR_DIA = 86_400;
/** Costa Rica es UTC−6 todo el año: igual que `reglas::dia_de_timestamp`. */
const AJUSTE_CR = 6 * 3_600;

/** Día del contrato para un instante (ms): `(timestamp − 6 h) / 86400`. */
export function diaDe(ms: number): number {
  return Math.floor((Math.floor(ms / 1000) - AJUSTE_CR) / SEGUNDOS_POR_DIA);
}

/** Instante (ms) de la siguiente medianoche de Costa Rica. */
export function proximaMedianoche(ms: number): number {
  return ((diaDe(ms) + 1) * SEGUNDOS_POR_DIA + AJUSTE_CR) * 1000;
}

/** "hh:mm:ss" que faltan para `objetivo` (nunca negativo). */
export function cuentaRegresiva(ahora: number, objetivo: number): string {
  const s = Math.max(0, Math.floor((objetivo - ahora) / 1000));
  const dos = (n: number) => String(n).padStart(2, "0");
  return `${dos(Math.floor(s / 3600))}:${dos(Math.floor((s % 3600) / 60))}:${dos(s % 60)}`;
}

// ---------- Errores del contrato ----------

/** Mensajes de `ErrorDado` (errores.rs). Dicen qué pasó y qué hacer. */
export const MENSAJES_ERROR: Record<number, string> = {
  1: "Ya usaste tus 5 tiros de hoy. Vuelve después de la medianoche de Costa Rica.",
  2: "Tu día terminó con tres 6 seguidos. Mañana arrancas de nuevo.",
  3: "El dado salió fuera de rango. Vuelve a lanzar.",
  4: "La fecha del ledger no es válida. Recarga la página.",
  5: "El puntaje se desbordó. Recarga la página.",
  6: "El estado del día no es coherente. Recarga la página.",
  7: "Ese bloqueo no está disponible en este tiro. Lanza sin bloquear.",
  8: "Esa combinación no está entre las ofertas. Elige una oferta: A, B o el par.",
  9: "Ese nombre no vale: usa de 1 a 24 caracteres, sin espacios al inicio ni al final.",
};

/** Nombre del error del contrato (`SinIntentos`…) → código. */
const CODIGOS: Record<string, number> = {
  SinIntentos: 1,
  DiaTerminado: 2,
  TiroFueraDeRango: 3,
  DiaFueraDeRango: 4,
  Desbordamiento: 5,
  EstadoInvalido: 6,
  BloqueoNoDisponible: 7,
  BloqueoInvalido: 8,
  NombreInvalido: 9,
};

/**
 * Inicio del comentario de cada error en `errores.rs`. El SDK, al leer un
 * error del contrato, entrega ese comentario en vez del nombre del error.
 */
const DOCS: [string, number][] = [
  ["El jugador ya usó sus 5 intentos", 1],
  ["El día terminó antes de tiempo", 2],
  ["El valor del dado está fuera", 3],
  ["El día calculado no cabe", 4],
  ["La suma/puntaje desbordó", 5],
  ["Estado interno inconsistente", 6],
  ["Se pidió bloquear sin ofertas", 7],
  ["La elección de bloqueo no corresponde", 8],
  ["El nombre no es válido", 9],
];

/** Código del contrato a partir de `Error(Contract, #N)`, del nombre o del comentario del error. */
export function codigoError(texto: string): number | undefined {
  const m = texto.match(/Error\(Contract, #(\d+)\)/);
  if (m) return Number(m[1]);
  const nombre = CODIGOS[texto.trim()];
  if (nombre !== undefined) return nombre;
  return DOCS.find(([inicio]) => texto.includes(inicio))?.[1];
}

export type TipoFallo = "rechazada" | "red" | "contrato" | "desconocido";

/** Clasifica un fallo de `lanzar` y da el mensaje para el jugador. */
export function describirFallo(texto: string): { tipo: TipoFallo; mensaje: string } {
  const codigo = codigoError(texto);
  if (codigo !== undefined) {
    return { tipo: "contrato", mensaje: MENSAJES_ERROR[codigo] ?? `El contrato rechazó el tiro (#${codigo}).` };
  }
  if (/declin|reject|rechaz|denied|cancel/i.test(texto)) {
    return { tipo: "rechazada", mensaje: "Cancelaste la firma. No se gastó ningún tiro." };
  }
  if (/fetch|network|timeout|ECONN|Failed to|502|503|504|429/i.test(texto)) {
    return { tipo: "red", mensaje: "No hay conexión con Testnet. Revisa tu internet y vuelve a lanzar." };
  }
  return { tipo: "desconocido", mensaje: `Algo falló: ${texto.slice(0, 160)}` };
}

// ---------- Bloqueos ----------

export type Eleccion = { oferta: "A" | "B" | "C"; caras: number[] } | null;

/** Lista que se manda a `lanzar` para una elección (vacía = sin bloqueo). */
export function listaBloqueo(eleccion: Eleccion): number[] {
  return eleccion ? [...eleccion.caras] : [];
}

/** Caras que pueden salir con estos bloqueos. */
export function carasPermitidas(bloqueadas: number[]): number[] {
  return CARAS.filter((c) => !bloqueadas.includes(c));
}

/** Ofertas vigentes de un estado, o `null`. */
export function ofertasDe(estado: EstadoDia | null): Ofertas | null {
  if (!estado || estado.ofertas.tag !== "Disponibles") return null;
  return estado.ofertas.values[0];
}

/** En qué momento del día está el jugador. */
export type Fase = "nuevo" | "medio" | "ultimo" | "terminado";

export function faseDe(estado: EstadoDia | null): Fase {
  if (!estado || estado.intentos === 0) return "nuevo";
  if (estado.cerrado || estado.intentos >= INTENTOS_POR_DIA) return "terminado";
  if (estado.intentos === INTENTOS_POR_DIA - 1) return "ultimo";
  return "medio";
}

/**
 * Recomendación 1 (opción A): un día a medias solo se cierra (racha, mejor y
 * top) cuando el jugador vuelve a tirar otro día. Se anima a usar los 5 tiros.
 */
/** `true` mientras hay un 1 pendiente de resolver (la página entra en modo peligro). */
export function enPeligro(estado: EstadoDia | null): boolean {
  return !!estado && estado.zona_peligro && !estado.cerrado;
}

export function avisoDiaIncompleto(estado: EstadoDia | null): string | null {
  if (!estado || estado.cerrado || estado.intentos === 0 || estado.intentos >= INTENTOS_POR_DIA) return null;
  const quedan = INTENTOS_POR_DIA - estado.intentos;
  return `Te ${quedan === 1 ? "queda 1 tiro" : `quedan ${quedan} tiros`}. Úsalos: un día a medias solo suma a tu racha y al top cuando vuelvas a jugar otro día.`;
}

// ---------- Efectos ----------

export type Sello = {
  titulo: string;
  detalle: string;
  /** "combo" = bueno, "mal" = pierde, "peligro" = puntos en riesgo, "neutro" = sin combo. */
  tono: "combo" | "mega" | "mal" | "peligro" | "neutro";
  /** Celebración extendida: lluvia de monedas (y en la escalerita, más larga). */
  fiesta?: "escalerita" | "jackpot";
};

const n = (x: bigint | number) => Number(x);

/** Qué pasa con el siguiente tiro si hay una cadena abierta. */
export function pistaCadena(par: boolean): string {
  return par ? "Cadena par: otro par multiplica y suma" : "Ojo, cadena impar: otro impar multiplica y resta";
}

/** Sello y texto para un efecto. */
export function selloDe(efecto: Efecto, finDia = false): Sello {
  switch (efecto.tag) {
    case "InicioCadena": {
      const [valor, puntos] = efecto.values;
      return { titulo: `+${n(puntos)}`, detalle: pistaCadena(valor % 2 === 0), tono: "neutro" };
    }
    case "ParPares": {
      const [a, b, puntos] = efecto.values;
      return { titulo: "¡Par de pares!", detalle: `${a} × ${b} = +${n(puntos)}`, tono: "combo" };
    }
    case "ParImpares": {
      const [a, b, puntos] = efecto.values;
      return { titulo: "Par de impares", detalle: `${a} × ${b} = ${n(puntos)}`, tono: "mal" };
    }
    case "Uno": {
      const [puntos] = efecto.values;
      if (finDia) {
        return { titulo: "¡Uy, un 1!", detalle: n(puntos) > 0 ? `Último tiro: se fueron ${n(puntos)} puntos` : "Último tiro: el día cierra en 0", tono: "mal" };
      }
      return {
        titulo: "¡Uy, un 1!",
        detalle: n(puntos) > 0 ? `${n(puntos)} puntos en riesgo: un 6 los salva y suma +50` : "Si el próximo es 6: jackpot de +50",
        tono: "peligro",
      };
    }
    case "Jackpot": {
      const [puntos] = efecto.values;
      return { titulo: "¡JACKPOT!", detalle: `6 después del 1: salvas tus puntos y +${n(puntos)}`, tono: "mega", fiesta: "jackpot" };
    }
    case "TresSeises": {
      const [dia, racha] = efecto.values;
      return { titulo: "Tres seises", detalle: `Se fue el día (${n(dia)}) y la racha (${n(racha)})`, tono: "mal" };
    }
    case "Escalerita": {
      const [puntos] = efecto.values;
      return { titulo: "¡Escalerita!", detalle: `Producto de la escalera: +${n(puntos)}`, tono: "mega", fiesta: "escalerita" };
    }
  }
}

/**
 * Tras un 1, si el tiro siguiente no fue 6, los puntos en riesgo se perdieron:
 * el sello lo dice antes del efecto normal del tiro.
 */
export function selloTrasRiesgo(sello: Sello, perdidos: number): Sello {
  if (perdidos <= 0) return sello;
  return { ...sello, detalle: `No salió 6: se fueron ${perdidos} puntos. ${sello.detalle}`, tono: sello.tono === "neutro" ? "mal" : sello.tono };
}

/** Dirección abreviada: GABC…WXYZ. */
export function corta(direccion: string): string {
  return direccion.length > 10 ? `${direccion.slice(0, 4)}…${direccion.slice(-4)}` : direccion;
}

// ---------- Nombres ----------

export const MAX_NOMBRE_BYTES = 24;

/**
 * Valida el nombre igual que el contrato (`nombres::validar_nombre`): 1 a 24
 * bytes UTF-8, sin caracteres de control ni espacios en los bordes.
 * Devuelve el mensaje de error, o `null` si es válido.
 */
export function validarNombre(nombre: string): string | null {
  const bytes = new TextEncoder().encode(nombre).length;
  if (bytes === 0) return "Escribe un nombre.";
  if (bytes > MAX_NOMBRE_BYTES) return `Muy largo: máximo ${MAX_NOMBRE_BYTES} bytes (las tildes y la ñ cuentan doble).`;
  if (nombre.trim() !== nombre) return "Sin espacios al inicio ni al final.";
  if (/\p{Cc}/u.test(nombre)) return "El nombre tiene caracteres no permitidos.";
  return null;
}

/** Escapa texto para meterlo en HTML: los nombres los escribe cualquiera. */
export function escaparHTML(texto: string): string {
  return texto.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] ?? c);
}

/** Nombre a mostrar: el elegido o la dirección abreviada. */
export function nombreVisible(direccion: string, nombres: Record<string, string>): string {
  return nombres[direccion] || corta(direccion);
}
