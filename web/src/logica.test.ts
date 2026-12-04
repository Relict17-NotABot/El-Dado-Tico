import { describe, expect, it } from "vitest";
import type { EstadoDia } from "./contrato";
import {
  avisoDiaIncompleto,
  escaparHTML,
  nombreVisible,
  validarNombre,
  enPeligro,
  carasPermitidas,
  codigoError,
  cuentaRegresiva,
  describirFallo,
  diaDe,
  faseDe,
  listaBloqueo,
  ofertasDe,
  proximaMedianoche,
  selloDe,
  selloTrasRiesgo,
} from "./logica";

// Mismo instante que las pruebas del contrato: MEDIODIA_CR = 1_796_320_800 s.
const MEDIODIA_CR = 1_796_320_800_000;

function estado(parcial: Partial<EstadoDia> = {}): EstadoDia {
  return {
    dia: 20790,
    intentos: 0,
    puntaje_dia: 0n,
    cerrado: false,
    cadena: { tag: "Vacia", values: undefined },
    seises_seguidos: 0,
    zona_peligro: false,
    ultimo: undefined,
    penultimo: undefined,
    ofertas: { tag: "Ninguna", values: undefined },
    ...parcial,
  };
}

describe("día de Costa Rica", () => {
  it("coincide con (timestamp − 6 h) / 86400 del contrato", () => {
    const s = MEDIODIA_CR / 1000;
    expect(diaDe(MEDIODIA_CR)).toBe(Math.floor((s - 21_600) / 86_400));
  });

  it("cambia justo a la medianoche de Costa Rica (06:00 UTC)", () => {
    const medianoche = Date.UTC(2026, 11, 4, 6, 0, 0);
    expect(diaDe(medianoche - 1000)).toBe(diaDe(medianoche) - 1);
    // 23:59 UTC del 3 de diciembre sigue siendo el 3 en Costa Rica (17:59).
    expect(diaDe(Date.UTC(2026, 11, 3, 23, 59))).toBe(diaDe(Date.UTC(2026, 11, 3, 6, 0)));
  });

  it("la próxima medianoche es el inicio del día siguiente", () => {
    const m = proximaMedianoche(MEDIODIA_CR);
    expect(m - MEDIODIA_CR).toBe(12 * 3_600_000);
    expect(diaDe(m)).toBe(diaDe(MEDIODIA_CR) + 1);
    expect(diaDe(m - 1)).toBe(diaDe(MEDIODIA_CR));
  });

  it("cuenta regresiva en hh:mm:ss y nunca negativa", () => {
    expect(cuentaRegresiva(0, 3_723_000)).toBe("01:02:03");
    expect(cuentaRegresiva(5000, 1000)).toBe("00:00:00");
  });
});

describe("errores del contrato", () => {
  it("lee el código de Error(Contract, #N)", () => {
    expect(codigoError("HostError: Error(Contract, #1)\nEvent log...")).toBe(1);
    expect(codigoError("Error(Contract, #8)")).toBe(8);
  });

  it("acepta el comentario del error que entrega el SDK", () => {
    expect(codigoError("El jugador ya usó sus 5 intentos del día.")).toBe(1);
    expect(codigoError("La elección de bloqueo no corresponde a las ofertas (combina ofertas, números…")).toBe(8);
    expect(describirFallo("Se pidió bloquear sin ofertas vigentes (intento 1, día nuevo o terminado).").tipo).toBe("contrato");
  });

  it("acepta el nombre que devuelven los bindings", () => {
    expect(codigoError("SinIntentos")).toBe(1);
    expect(codigoError("BloqueoNoDisponible")).toBe(7);
  });

  it("clasifica firma rechazada, red y contrato", () => {
    expect(describirFallo("User declined access").tipo).toBe("rechazada");
    expect(describirFallo("TypeError: Failed to fetch").tipo).toBe("red");
    const f = describirFallo("Error(Contract, #2)");
    expect(f.tipo).toBe("contrato");
    expect(f.mensaje).toMatch(/tres 6/);
  });

  it("tiene mensaje para los 8 errores de ErrorDado", () => {
    for (let i = 1; i <= 8; i++) expect(describirFallo(`Error(Contract, #${i})`).mensaje).not.toMatch(/rechazó/);
  });
});

describe("bloqueos", () => {
  it("sin elección se manda una lista vacía", () => {
    expect(listaBloqueo(null)).toEqual([]);
    expect(listaBloqueo({ oferta: "C", caras: [2, 5] })).toEqual([2, 5]);
  });

  it("tacha las caras bloqueadas", () => {
    expect(carasPermitidas([])).toEqual([1, 2, 3, 4, 5, 6]);
    expect(carasPermitidas([1, 6])).toEqual([2, 3, 4, 5]);
  });

  it("lee las ofertas del estado", () => {
    expect(ofertasDe(null)).toBeNull();
    expect(ofertasDe(estado())).toBeNull();
    const o = { a: 2, b: 4, par: [6, 1] as const };
    expect(ofertasDe(estado({ ofertas: { tag: "Disponibles", values: [o] } }))).toEqual(o);
  });
});

describe("fases del día", () => {
  it("recorre nuevo → medio → último → terminado", () => {
    expect(faseDe(null)).toBe("nuevo");
    expect(faseDe(estado())).toBe("nuevo");
    expect(faseDe(estado({ intentos: 1 }))).toBe("medio");
    expect(faseDe(estado({ intentos: 3 }))).toBe("medio");
    expect(faseDe(estado({ intentos: 4 }))).toBe("ultimo");
    expect(faseDe(estado({ intentos: 5, cerrado: true }))).toBe("terminado");
  });

  it("tres seises cierran el día antes del quinto tiro", () => {
    expect(faseDe(estado({ intentos: 3, cerrado: true }))).toBe("terminado");
  });
});

describe("sellos", () => {
  it("combos buenos, megas y pérdidas", () => {
    expect(selloDe({ tag: "ParPares", values: [2, 4, 8n] }).tono).toBe("combo");
    expect(selloDe({ tag: "Jackpot", values: [50n] }).tono).toBe("mega");
    expect(selloDe({ tag: "Escalerita", values: [60n] }).detalle).toContain("60");
    expect(selloDe({ tag: "Uno", values: [23n] }).detalle).toContain("23");
    expect(selloDe({ tag: "TresSeises", values: [10n, 37n] }).tono).toBe("mal");
    expect(selloDe({ tag: "ParImpares", values: [3, 5, -15n] }).tono).toBe("mal");
    expect(selloDe({ tag: "InicioCadena", values: [4, 4n] }).tono).toBe("neutro");
  });

  it("con cadena impar avisa que otro impar resta, no lo recomienda", () => {
    const impar = selloDe({ tag: "InicioCadena", values: [3, 3n] }).detalle;
    expect(impar).toMatch(/resta/);
    expect(impar).not.toMatch(/busca/);
    expect(selloDe({ tag: "InicioCadena", values: [4, 4n] }).detalle).toMatch(/suma/);
  });
});

describe("puntos en riesgo tras un 1", () => {
  it("el 1 avisa que los puntos están en riesgo, no perdidos", () => {
    const d = selloDe({ tag: "Uno", values: [20n] }).detalle;
    expect(d).toMatch(/en riesgo/);
    expect(d).toMatch(/6/);
  });

  it("el 1 en el último tiro sí los pierde", () => {
    expect(selloDe({ tag: "Uno", values: [20n] }, true).detalle).toMatch(/se fueron 20/);
  });

  it("si no salió 6 después del 1, el sello dice cuánto se perdió", () => {
    const s = selloTrasRiesgo(selloDe({ tag: "InicioCadena", values: [3, 3n] }), 20);
    expect(s.detalle).toMatch(/se fueron 20/);
    expect(s.tono).toBe("mal");
    expect(selloTrasRiesgo(selloDe({ tag: "InicioCadena", values: [3, 3n] }), 0).detalle).not.toMatch(/se fueron/);
  });
});

describe("día incompleto (recomendación 1, opción A)", () => {
  it("solo avisa con el día empezado y sin cerrar", () => {
    expect(avisoDiaIncompleto(null)).toBeNull();
    expect(avisoDiaIncompleto(estado())).toBeNull();
    expect(avisoDiaIncompleto(estado({ intentos: 5, cerrado: true }))).toBeNull();
    expect(avisoDiaIncompleto(estado({ intentos: 3, cerrado: true }))).toBeNull();
  });

  it("dice cuántos tiros quedan y que un día a medias cuenta al volver", () => {
    expect(avisoDiaIncompleto(estado({ intentos: 2 }))).toMatch(/quedan 3 tiros/);
    const ultimo = avisoDiaIncompleto(estado({ intentos: 4 }));
    expect(ultimo).toMatch(/queda 1 tiro/);
    expect(ultimo).toMatch(/vuelvas a jugar/);
  });
});

describe("modo peligro tras un 1", () => {
  it("el sello del 1 es de peligro mientras hay tiro para salvarlo", () => {
    expect(selloDe({ tag: "Uno", values: [20n] }).tono).toBe("peligro");
    expect(selloDe({ tag: "Uno", values: [20n] }, true).tono).toBe("mal");
  });

  it("la página está en peligro solo con zona activa y día abierto", () => {
    expect(enPeligro(null)).toBe(false);
    expect(enPeligro(estado({ intentos: 2 }))).toBe(false);
    expect(enPeligro(estado({ intentos: 2, zona_peligro: true }))).toBe(true);
    expect(enPeligro(estado({ intentos: 5, zona_peligro: true, cerrado: true }))).toBe(false);
  });
});

describe("fiesta de monedas", () => {
  it("escalerita y jackpot traen lluvia de monedas; los demás no", () => {
    expect(selloDe({ tag: "Escalerita", values: [120n] }).fiesta).toBe("escalerita");
    expect(selloDe({ tag: "Jackpot", values: [50n] }).fiesta).toBe("jackpot");
    expect(selloDe({ tag: "ParPares", values: [2, 4, 8n] }).fiesta).toBeUndefined();
  });
});

describe("nombres", () => {
  it("valida igual que el contrato (1 a 24 bytes, sin espacios en los bordes)", () => {
    expect(validarNombre("Elías")).toBeNull();
    expect(validarNombre("x".repeat(24))).toBeNull();
    expect(validarNombre("")).toMatch(/Escribe/);
    expect(validarNombre("x".repeat(25))).toMatch(/largo/);
    // 13 "ñ" son 26 bytes aunque sean 13 caracteres.
    expect(validarNombre("ñ".repeat(13))).toMatch(/largo/);
    expect(validarNombre(" Tico")).toMatch(/espacios/);
    expect(validarNombre("a\nb")).toMatch(/no permitidos/);
  });

  it("escapa HTML: un nombre no puede inyectar código", () => {
    expect(escaparHTML('<img src=x onerror="alert(1)">')).toBe("&lt;img src=x onerror=&quot;alert(1)&quot;&gt;");
  });

  it("muestra el nombre o la dirección abreviada", () => {
    const g = "GD2EDV7RHQ2QSKE22VVXFZUZOU7RLFP7XGELRZ2A2MFJYRS6Z4UNRMW3";
    expect(nombreVisible(g, { [g]: "Jugador Dos" })).toBe("Jugador Dos");
    expect(nombreVisible(g, {})).toBe("GD2E…RMW3");
  });

  it("reconoce el error NombreInvalido del contrato", () => {
    expect(describirFallo("El nombre no es válido: vacío, de más de 24 bytes…").mensaje).toMatch(/nombre no vale/);
  });
});
