import { Buffer } from "buffer";
import { Address } from "@stellar/stellar-sdk";
import {
  AssembledTransaction,
  Client as ContractClient,
  ClientOptions as ContractClientOptions,
  MethodOptions,
  Result,
  Spec as ContractSpec,
} from "@stellar/stellar-sdk/contract";
import type {
  u32,
  i32,
  u64,
  i64,
  u128,
  i128,
  u256,
  i256,
  Option,
  Timepoint,
  Duration,
} from "@stellar/stellar-sdk/contract";
export * from "@stellar/stellar-sdk";
export * as contract from "@stellar/stellar-sdk/contract";
export * as rpc from "@stellar/stellar-sdk/rpc";

if (typeof window !== "undefined") {
  //@ts-ignore Buffer exists
  window.Buffer = window.Buffer || Buffer;
}


export const networks = {
  testnet: {
    networkPassphrase: "Test SDF Network ; September 2015",
    contractId: "CAEVOKICGLABDM7QADZPNU7354WBWFUFXIONJIPRB3GSEDTKWX53YTJD",
  }
} as const


/**
 * Estadísticas persistentes de un jugador.
 */
export interface Stats {
  /**
 * Racha acumulada (se reinicia si el jugador salta un día).
 */
acumulado: i64;
  /**
 * Día con un estado sin cerrar (0 = ninguno). Permite el cierre perezoso.
 */
dia_activo: u32;
  /**
 * Mejor acumulado histórico; ordena el top 10.
 */
mejor: i64;
  /**
 * Puntaje del día activo. Se guarda aquí (persistente) para que el cierre
 * perezoso funcione aunque la entrada `temporary` del día ya haya expirado.
 */
puntaje_activo: i64;
  /**
 * Último día cerrado (0 = ninguno).
 */
ultimo_dia: u32;
}

/**
 * Equivalente a `Option<TiroPendiente>`.
 * 
 * `soroban-sdk` 30 no genera la conversión XDR (`testutils`) de un
 * `Option<struct propio>` dentro de un `#[contracttype]`, así que se usa un
 * enum con el mismo significado. El frontend lo recibe como unión etiquetada.
 */
export type Cadena = {tag: "Vacia", values: void} | {tag: "Pendiente", values: readonly [TiroPendiente]};

/**
 * Efecto aplicado por un tiro. `puntos` es el cambio pedido al puntaje
 * del día (puede ser negativo); el puntaje resultante nunca baja de 0.
 * Las variantes del `contracttype` usan campos posicionales.
 */
export type Efecto = {tag: "InicioCadena", values: readonly [u32, i64]} | {tag: "ParPares", values: readonly [u32, u32, i64]} | {tag: "ParImpares", values: readonly [u32, u32, i64]} | {tag: "Uno", values: readonly [i64]} | {tag: "Jackpot", values: readonly [i64]} | {tag: "TresSeises", values: readonly [i64, i64]} | {tag: "Escalerita", values: readonly [i64]};


/**
 * Ofertas de bloqueo para el siguiente tiro. Los cuatro números son distintos.
 */
export interface Ofertas {
  /**
 * Oferta A: un número.
 */
a: u32;
  /**
 * Oferta B: otro número.
 */
b: u32;
  /**
 * Oferta C: un par; se puede bloquear uno de los dos o ambos.
 */
par: readonly [u32, u32];
}


/**
 * Estado de un jugador en un día concreto.
 * 
 * Se guarda bajo la clave `DataKey::Dia(jugador, dia)`, por lo que el número
 * de día va siempre incluido en la clave: nunca dependemos de que expire una
 * entrada para reiniciar el día.
 */
export interface EstadoDia {
  /**
 * Tiro que abrió la cadena de pares/impares y espera pareja.
 * Se expone en `ver_estado` para que el frontend muestre la cadena en curso.
 */
cadena: Cadena;
  /**
 * `true` cuando el día terminó: por el quinto tiro o por tres 6 seguidos.
 * Cumple el papel de `terminado`; tras tres 6 `lanzar` devuelve `DiaTerminado`.
 */
cerrado: boolean;
  /**
 * Número de día (medianoche de Costa Rica).
 */
dia: u32;
  /**
 * Tiros realizados hasta ahora (0..=5).
 */
intentos: u32;
  /**
 * Ofertas de bloqueo para el siguiente tiro (solo tras los intentos 1 a 4).
 * Equivale a `Option<Ofertas>` (ver `OfertasDia`).
 */
ofertas: OfertasDia;
  /**
 * Penúltimo tiro real desde la última escalerita.
 */
penultimo: Option<u32>;
  /**
 * Puntaje acumulado del día; nunca baja de 0.
 */
puntaje_dia: i64;
  /**
 * Seises consecutivos en este día (el 6 del jackpot también cuenta).
 */
seises_seguidos: u32;
  /**
 * Último tiro real desde la última escalerita (historial de escaleras).
 */
ultimo: Option<u32>;
  /**
 * `true` si el tiro anterior fue un 1. Dura solo un tiro.
 */
zona_peligro: boolean;
}


/**
 * Una entrada del ranking. Solo se guardan 10.
 */
export interface EntradaTop {
  jugador: string;
  mejor: i64;
}

/**
 * Equivalente a `Option<Ofertas>`: como con `Cadena`, `soroban-sdk` 30 no
 * genera la conversión XDR de pruebas de un `Option<struct propio>`.
 */
export type OfertasDia = {tag: "Ninguna", values: void} | {tag: "Disponibles", values: readonly [Ofertas]};



/**
 * Resultado devuelto por `lanzar` y publicado como evento.
 */
export interface ResultadoTiro {
  /**
 * Caras bloqueadas en este tiro (vacío si no se bloqueó nada).
 */
bloqueados: Array<u32>;
  dia: u32;
  efecto: Efecto;
  fin_dia: boolean;
  intentos: u32;
  /**
 * Ofertas de bloqueo para el siguiente tiro (`Ninguna` si el día terminó).
 */
ofertas: OfertasDia;
  puntaje_dia: i64;
  valor: u32;
}


/**
 * Tiro pendiente de una cadena de pares/impares.
 */
export interface TiroPendiente {
  /**
 * `true` si el valor es par.
 */
par: boolean;
  /**
 * Valor del tiro (1..=6).
 */
valor: u32;
}

export const ErrorDado = {
  /**
   * El jugador ya usó sus 5 intentos del día.
   */
  1: {message:"SinIntentos"},
  /**
   * El día terminó antes de tiempo por tres 6 seguidos.
   */
  2: {message:"DiaTerminado"},
  /**
   * El valor del dado está fuera de 1..=6.
   */
  3: {message:"TiroFueraDeRango"},
  /**
   * El día calculado no cabe en u32.
   */
  4: {message:"DiaFueraDeRango"},
  /**
   * La suma/puntaje desbordó i64.
   */
  5: {message:"Desbordamiento"},
  /**
   * Estado interno inconsistente (por ejemplo, un día cerrado mal marcado).
   */
  6: {message:"EstadoInvalido"},
  /**
   * Se pidió bloquear sin ofertas vigentes (intento 1, día nuevo o terminado).
   */
  7: {message:"BloqueoNoDisponible"},
  /**
   * La elección de bloqueo no corresponde a las ofertas (combina ofertas,
   * números no ofrecidos, duplicados, más de 2 o fuera de 1..=6).
   */
  8: {message:"BloqueoInvalido"},
  /**
   * El nombre no es válido: vacío, de más de 24 bytes, con caracteres de
   * control, con espacios al inicio o al final, o que no es UTF-8.
   */
  9: {message:"NombreInvalido"}
}

export interface Client {
  /**
   * Construct and simulate a lanzar transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Lanza el dado para `jugador`. Máximo 5 intentos por día de Costa Rica.
   * 
   * `bloquear` es la elección de bloqueo para este tiro (vacía si no se
   * bloquea nada); debe corresponder a las ofertas guardadas en el día.
   */
  lanzar: ({jugador, bloquear}: {jugador: string, bloquear: Array<u32>}, options?: MethodOptions) => Promise<AssembledTransaction<Result<ResultadoTiro>>>

  /**
   * Construct and simulate a ver_top transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Top 10 ordenado de mayor a menor `mejor`.
   */
  ver_top: (options?: MethodOptions) => Promise<AssembledTransaction<Array<EntradaTop>>>

  /**
   * Construct and simulate a ver_estado transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Estado del día actual del jugador (vacío si todavía no ha tirado hoy).
   */
  ver_estado: ({jugador}: {jugador: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<EstadoDia>>>

  /**
   * Construct and simulate a ver_jugador transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Estadísticas del jugador. Si tiene un día anterior sin terminar, se
   * muestra ya cerrado (sin escribir: el cierre real ocurre en `lanzar`).
   */
  ver_jugador: ({jugador}: {jugador: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Stats>>>

  /**
   * Construct and simulate a ver_nombres transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Nombres de hasta 10 jugadores, en el mismo orden (texto vacío si no
   * eligió nombre). Pensado para mostrar el top con nombres.
   */
  ver_nombres: ({jugadores}: {jugadores: Array<string>}, options?: MethodOptions) => Promise<AssembledTransaction<Array<string>>>

  /**
   * Construct and simulate a poner_nombre transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Pone (o cambia) el nombre visible del jugador. Requiere su firma.
   * 1 a 24 bytes UTF-8, sin caracteres de control ni espacios en los bordes.
   */
  poner_nombre: ({jugador, nombre}: {jugador: string, nombre: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

}
export class Client extends ContractClient {
  static async deploy<T = Client>(
    /** Options for initializing a Client as well as for calling a method, with extras specific to deploying. */
    options: MethodOptions &
      Omit<ContractClientOptions, "contractId"> & {
        /** The hash of the Wasm blob, which must already be installed on-chain. */
        wasmHash: Buffer | string;
        /** Salt used to generate the contract's ID. Passed through to {@link Operation.createCustomContract}. Default: random. */
        salt?: Buffer | Uint8Array;
        /** The format used to decode `wasmHash`, if it's provided as a string. */
        format?: "hex" | "base64";
      }
  ): Promise<AssembledTransaction<T>> {
    return ContractClient.deploy(null, options)
  }
  constructor(public readonly options: ContractClientOptions) {
    super(
      new ContractSpec([ "AAAAAAAAANRMYW56YSBlbCBkYWRvIHBhcmEgYGp1Z2Fkb3JgLiBNw6F4aW1vIDUgaW50ZW50b3MgcG9yIGTDrWEgZGUgQ29zdGEgUmljYS4KCmBibG9xdWVhcmAgZXMgbGEgZWxlY2Npw7NuIGRlIGJsb3F1ZW8gcGFyYSBlc3RlIHRpcm8gKHZhY8OtYSBzaSBubyBzZQpibG9xdWVhIG5hZGEpOyBkZWJlIGNvcnJlc3BvbmRlciBhIGxhcyBvZmVydGFzIGd1YXJkYWRhcyBlbiBlbCBkw61hLgAAAAZsYW56YXIAAAAAAAIAAAAAAAAAB2p1Z2Fkb3IAAAAAEwAAAAAAAAAIYmxvcXVlYXIAAAPqAAAABAAAAAEAAAPpAAAH0AAAAA1SZXN1bHRhZG9UaXJvAAAAAAAH0AAAAAlFcnJvckRhZG8AAAA=",
        "AAAAAAAAAClUb3AgMTAgb3JkZW5hZG8gZGUgbWF5b3IgYSBtZW5vciBgbWVqb3JgLgAAAAAAAAd2ZXJfdG9wAAAAAAAAAAABAAAD6gAAB9AAAAAKRW50cmFkYVRvcAAA",
        "AAAAAAAAAElFc3RhZG8gZGVsIGTDrWEgYWN0dWFsIGRlbCBqdWdhZG9yICh2YWPDrW8gc2kgdG9kYXbDrWEgbm8gaGEgdGlyYWRvIGhveSkuAAAAAAAACnZlcl9lc3RhZG8AAAAAAAEAAAAAAAAAB2p1Z2Fkb3IAAAAAEwAAAAEAAAPpAAAH0AAAAAlFc3RhZG9EaWEAAAAAAAfQAAAACUVycm9yRGFkbwAAAA==",
        "AAAAAAAAAItFc3RhZMOtc3RpY2FzIGRlbCBqdWdhZG9yLiBTaSB0aWVuZSB1biBkw61hIGFudGVyaW9yIHNpbiB0ZXJtaW5hciwgc2UKbXVlc3RyYSB5YSBjZXJyYWRvIChzaW4gZXNjcmliaXI6IGVsIGNpZXJyZSByZWFsIG9jdXJyZSBlbiBgbGFuemFyYCkuAAAAAAt2ZXJfanVnYWRvcgAAAAABAAAAAAAAAAdqdWdhZG9yAAAAABMAAAABAAAD6QAAB9AAAAAFU3RhdHMAAAAAAAfQAAAACUVycm9yRGFkbwAAAA==",
        "AAAAAAAAAH5Ob21icmVzIGRlIGhhc3RhIDEwIGp1Z2Fkb3JlcywgZW4gZWwgbWlzbW8gb3JkZW4gKHRleHRvIHZhY8OtbyBzaSBubwplbGlnacOzIG5vbWJyZSkuIFBlbnNhZG8gcGFyYSBtb3N0cmFyIGVsIHRvcCBjb24gbm9tYnJlcy4AAAAAAAt2ZXJfbm9tYnJlcwAAAAABAAAAAAAAAAlqdWdhZG9yZXMAAAAAAAPqAAAAEwAAAAEAAAPqAAAAEA==",
        "AAAAAAAAAIpQb25lIChvIGNhbWJpYSkgZWwgbm9tYnJlIHZpc2libGUgZGVsIGp1Z2Fkb3IuIFJlcXVpZXJlIHN1IGZpcm1hLgoxIGEgMjQgYnl0ZXMgVVRGLTgsIHNpbiBjYXJhY3RlcmVzIGRlIGNvbnRyb2wgbmkgZXNwYWNpb3MgZW4gbG9zIGJvcmRlcy4AAAAAAAxwb25lcl9ub21icmUAAAACAAAAAAAAAAdqdWdhZG9yAAAAABMAAAAAAAAABm5vbWJyZQAAAAAAEAAAAAEAAAPpAAAAAgAAB9AAAAAJRXJyb3JEYWRvAAAA",
        "AAAAAAAAAEJHdWFyZGEgbGEgdmVyc2nDs24gZW4gYWxtYWNlbmFtaWVudG8gZGUgaW5zdGFuY2lhIHkgbGUgYXNpZ25hIFRUTC4AAAAAAA1fX2NvbnN0cnVjdG9yAAAAAAAAAAAAAAA=",
        "AAAAAQAAAClFc3RhZMOtc3RpY2FzIHBlcnNpc3RlbnRlcyBkZSB1biBqdWdhZG9yLgAAAAAAAAAAAAAFU3RhdHMAAAAAAAAFAAAAOlJhY2hhIGFjdW11bGFkYSAoc2UgcmVpbmljaWEgc2kgZWwganVnYWRvciBzYWx0YSB1biBkw61hKS4AAAAAAAlhY3VtdWxhZG8AAAAAAAAHAAAASETDrWEgY29uIHVuIGVzdGFkbyBzaW4gY2VycmFyICgwID0gbmluZ3VubykuIFBlcm1pdGUgZWwgY2llcnJlIHBlcmV6b3NvLgAAAApkaWFfYWN0aXZvAAAAAAAEAAAALU1lam9yIGFjdW11bGFkbyBoaXN0w7NyaWNvOyBvcmRlbmEgZWwgdG9wIDEwLgAAAAAAAAVtZWpvcgAAAAAAAAcAAACUUHVudGFqZSBkZWwgZMOtYSBhY3Rpdm8uIFNlIGd1YXJkYSBhcXXDrSAocGVyc2lzdGVudGUpIHBhcmEgcXVlIGVsIGNpZXJyZQpwZXJlem9zbyBmdW5jaW9uZSBhdW5xdWUgbGEgZW50cmFkYSBgdGVtcG9yYXJ5YCBkZWwgZMOtYSB5YSBoYXlhIGV4cGlyYWRvLgAAAA5wdW50YWplX2FjdGl2bwAAAAAABwAAACPDmmx0aW1vIGTDrWEgY2VycmFkbyAoMCA9IG5pbmd1bm8pLgAAAAAKdWx0aW1vX2RpYQAAAAAABA==",
        "AAAAAgAAAQFFcXVpdmFsZW50ZSBhIGBPcHRpb248VGlyb1BlbmRpZW50ZT5gLgoKYHNvcm9iYW4tc2RrYCAzMCBubyBnZW5lcmEgbGEgY29udmVyc2nDs24gWERSIChgdGVzdHV0aWxzYCkgZGUgdW4KYE9wdGlvbjxzdHJ1Y3QgcHJvcGlvPmAgZGVudHJvIGRlIHVuIGAjW2NvbnRyYWN0dHlwZV1gLCBhc8OtIHF1ZSBzZSB1c2EgdW4KZW51bSBjb24gZWwgbWlzbW8gc2lnbmlmaWNhZG8uIEVsIGZyb250ZW5kIGxvIHJlY2liZSBjb21vIHVuacOzbiBldGlxdWV0YWRhLgAAAAAAAAAAAAAGQ2FkZW5hAAAAAAACAAAAAAAAADNObyBoYXkgdGlybyBwZW5kaWVudGU6IGVsIHNpZ3VpZW50ZSBlbXBpZXphIGNhZGVuYS4AAAAABVZhY2lhAAAAAAAAAQAAADFIYXkgdW4gdGlybyBlc3BlcmFuZG8gcGFyZWphIGRlIGxhIG1pc21hIHBhcmlkYWQuAAAAAAAACVBlbmRpZW50ZQAAAAAAAAEAAAfQAAAADVRpcm9QZW5kaWVudGUAAAA=",
        "AAAAAgAAAMVFZmVjdG8gYXBsaWNhZG8gcG9yIHVuIHRpcm8uIGBwdW50b3NgIGVzIGVsIGNhbWJpbyBwZWRpZG8gYWwgcHVudGFqZQpkZWwgZMOtYSAocHVlZGUgc2VyIG5lZ2F0aXZvKTsgZWwgcHVudGFqZSByZXN1bHRhbnRlIG51bmNhIGJhamEgZGUgMC4KTGFzIHZhcmlhbnRlcyBkZWwgYGNvbnRyYWN0dHlwZWAgdXNhbiBjYW1wb3MgcG9zaWNpb25hbGVzLgAAAAAAAAAAAAAGRWZlY3RvAAAAAAAHAAAAAQAAADpFbCB0aXJvIGVtcGllemEgY2FkZW5hIHkgc3VtYSBzdSB2YWxvcjogYCh2YWxvciwgcHVudG9zKWAuAAAAAAAMSW5pY2lvQ2FkZW5hAAAAAgAAAAQAAAAHAAAAAQAAAEZQYXIgZGUgcGFyZXM6IHN1bWEgYGFudGVyaW9yIMOXIGFjdHVhbGA6IGAoYW50ZXJpb3IsIGFjdHVhbCwgcHVudG9zKWAuAAAAAAAIUGFyUGFyZXMAAAADAAAABAAAAAQAAAAHAAAAAQAAAE1QYXIgZGUgaW1wYXJlczogcmVzdGEgYGFudGVyaW9yIMOXIGFjdHVhbGA6IGAoYW50ZXJpb3IsIGFjdHVhbCwgcHVudG9zIDwgMClgLgAAAAAAAApQYXJJbXBhcmVzAAAAAAADAAAABAAAAAQAAAAHAAAAAQAAAJJTYWxpw7MgdW4gMTogbG9zIHB1bnRvcyBkZWwgZMOtYSBxdWVkYW4gZW4gcmllc2dvIGhhc3RhIGVsIHNpZ3VpZW50ZSB0aXJvCih1biA2IGxvcyBzYWx2YSkuIGAocHVudG9zX2VuX3JpZXNnbylgOyBlbiBlbCBxdWludG8gdGlybyBzZSBwaWVyZGVuIHlhLgAAAAAAA1VubwAAAAABAAAABwAAAAEAAABLU2FsacOzIHVuIDYganVzdG8gZGVzcHXDqXMgZGUgdW4gMTogYChwdW50b3NfZ2FuYWRvcylgIChzaWVtcHJlIGBKQUNLUE9UYCkuAAAAAAdKYWNrcG90AAAAAAEAAAAHAAAAAQAAAGpUcmVzIDYgc2VndWlkb3M6IHNlIHBpZXJkZSBlbCBkw61hIHkgbGEgcmFjaGEuCmAocHVudGFqZV9kaWFfcGVyZGlkbywgcmFjaGFfcGVyZGlkYSlgLiBgbWVqb3JgIG5vIHNlIHRvY2EuAAAAAAAKVHJlc1NlaXNlcwAAAAAAAgAAAAcAAAAHAAAAAQAAAGRFc2NhbGVyaXRhIGFzY2VuZGVudGUgYG4sIG4rMSwgbisyYDogc3VtYSBgbsK3KG4rMSnCtyhuKzIpYCBlbiBsdWdhciBkZWwKdmFsb3IgZGVsIHRpcm8uIGAocHVudG9zKWAuAAAACkVzY2FsZXJpdGEAAAAAAAEAAAAH",
        "AAAAAQAAAE1PZmVydGFzIGRlIGJsb3F1ZW8gcGFyYSBlbCBzaWd1aWVudGUgdGlyby4gTG9zIGN1YXRybyBuw7ptZXJvcyBzb24gZGlzdGludG9zLgAAAAAAAAAAAAAHT2ZlcnRhcwAAAAADAAAAFU9mZXJ0YSBBOiB1biBuw7ptZXJvLgAAAAAAAAFhAAAAAAAABAAAABdPZmVydGEgQjogb3RybyBuw7ptZXJvLgAAAAABYgAAAAAAAAQAAAA7T2ZlcnRhIEM6IHVuIHBhcjsgc2UgcHVlZGUgYmxvcXVlYXIgdW5vIGRlIGxvcyBkb3MgbyBhbWJvcy4AAAAAA3BhcgAAAAPtAAAAAgAAAAQAAAAE",
        "AAAAAQAAAOJFc3RhZG8gZGUgdW4ganVnYWRvciBlbiB1biBkw61hIGNvbmNyZXRvLgoKU2UgZ3VhcmRhIGJham8gbGEgY2xhdmUgYERhdGFLZXk6OkRpYShqdWdhZG9yLCBkaWEpYCwgcG9yIGxvIHF1ZSBlbCBuw7ptZXJvCmRlIGTDrWEgdmEgc2llbXByZSBpbmNsdWlkbyBlbiBsYSBjbGF2ZTogbnVuY2EgZGVwZW5kZW1vcyBkZSBxdWUgZXhwaXJlIHVuYQplbnRyYWRhIHBhcmEgcmVpbmljaWFyIGVsIGTDrWEuAAAAAAAAAAAACUVzdGFkb0RpYQAAAAAAAAoAAACGVGlybyBxdWUgYWJyacOzIGxhIGNhZGVuYSBkZSBwYXJlcy9pbXBhcmVzIHkgZXNwZXJhIHBhcmVqYS4KU2UgZXhwb25lIGVuIGB2ZXJfZXN0YWRvYCBwYXJhIHF1ZSBlbCBmcm9udGVuZCBtdWVzdHJlIGxhIGNhZGVuYSBlbiBjdXJzby4AAAAAAAZjYWRlbmEAAAAAB9AAAAAGQ2FkZW5hAAAAAACXYHRydWVgIGN1YW5kbyBlbCBkw61hIHRlcm1pbsOzOiBwb3IgZWwgcXVpbnRvIHRpcm8gbyBwb3IgdHJlcyA2IHNlZ3VpZG9zLgpDdW1wbGUgZWwgcGFwZWwgZGUgYHRlcm1pbmFkb2A7IHRyYXMgdHJlcyA2IGBsYW56YXJgIGRldnVlbHZlIGBEaWFUZXJtaW5hZG9gLgAAAAAHY2VycmFkbwAAAAABAAAAK07Dum1lcm8gZGUgZMOtYSAobWVkaWFub2NoZSBkZSBDb3N0YSBSaWNhKS4AAAAAA2RpYQAAAAAEAAAAJVRpcm9zIHJlYWxpemFkb3MgaGFzdGEgYWhvcmEgKDAuLj01KS4AAAAAAAAIaW50ZW50b3MAAAAEAAAAek9mZXJ0YXMgZGUgYmxvcXVlbyBwYXJhIGVsIHNpZ3VpZW50ZSB0aXJvIChzb2xvIHRyYXMgbG9zIGludGVudG9zIDEgYSA0KS4KRXF1aXZhbGUgYSBgT3B0aW9uPE9mZXJ0YXM+YCAodmVyIGBPZmVydGFzRGlhYCkuAAAAAAAHb2ZlcnRhcwAAAAfQAAAACk9mZXJ0YXNEaWEAAAAAADFQZW7Dumx0aW1vIHRpcm8gcmVhbCBkZXNkZSBsYSDDumx0aW1hIGVzY2FsZXJpdGEuAAAAAAAACXBlbnVsdGltbwAAAAAAA+gAAAAEAAAALFB1bnRhamUgYWN1bXVsYWRvIGRlbCBkw61hOyBudW5jYSBiYWphIGRlIDAuAAAAC3B1bnRhamVfZGlhAAAAAAcAAABEU2Vpc2VzIGNvbnNlY3V0aXZvcyBlbiBlc3RlIGTDrWEgKGVsIDYgZGVsIGphY2twb3QgdGFtYmnDqW4gY3VlbnRhKS4AAAAPc2Vpc2VzX3NlZ3VpZG9zAAAAAAQAAABHw5psdGltbyB0aXJvIHJlYWwgZGVzZGUgbGEgw7psdGltYSBlc2NhbGVyaXRhIChoaXN0b3JpYWwgZGUgZXNjYWxlcmFzKS4AAAAABnVsdGltbwAAAAAD6AAAAAQAAAA3YHRydWVgIHNpIGVsIHRpcm8gYW50ZXJpb3IgZnVlIHVuIDEuIER1cmEgc29sbyB1biB0aXJvLgAAAAAMem9uYV9wZWxpZ3JvAAAAAQ==",
        "AAAAAQAAACxVbmEgZW50cmFkYSBkZWwgcmFua2luZy4gU29sbyBzZSBndWFyZGFuIDEwLgAAAAAAAAAKRW50cmFkYVRvcAAAAAAAAgAAAAAAAAAHanVnYWRvcgAAAAATAAAAAAAAAAVtZWpvcgAAAAAAAAc=",
        "AAAAAgAAAItFcXVpdmFsZW50ZSBhIGBPcHRpb248T2ZlcnRhcz5gOiBjb21vIGNvbiBgQ2FkZW5hYCwgYHNvcm9iYW4tc2RrYCAzMCBubwpnZW5lcmEgbGEgY29udmVyc2nDs24gWERSIGRlIHBydWViYXMgZGUgdW4gYE9wdGlvbjxzdHJ1Y3QgcHJvcGlvPmAuAAAAAAAAAAAKT2ZlcnRhc0RpYQAAAAAAAgAAAAAAAAAzU2luIG9mZXJ0YXM6IGludGVudG8gMSwgZMOtYSB0ZXJtaW5hZG8gbyB5YSB1c2FkYXMuAAAAAAdOaW5ndW5hAAAAAAEAAAA7T2ZlcnRhcyB2aWdlbnRlcyBwYXJhIGVsIHNpZ3VpZW50ZSB0aXJvIGRlIGVzdGUgbWlzbW8gZMOtYS4AAAAAC0Rpc3BvbmlibGVzAAAAAAEAAAfQAAAAB09mZXJ0YXMA",
        "AAAABQAAAEpFdmVudG8gcHVibGljYWRvIGVuIGNhZGEgdGlyby4gVMOzcGljb3M6IGAoImRhZG9fdGljbyIsICJ0aXJvIiwganVnYWRvcilgLgAAAAAAAAAAAApUaXJvRXZlbnRvAAAAAAACAAAACWRhZG9fdGljbwAAAAAAAAR0aXJvAAAACQAAAAAAAAAHanVnYWRvcgAAAAATAAAAAQAAAAAAAAADZGlhAAAAAAQAAAAAAAAAAAAAAAV2YWxvcgAAAAAAAAQAAAAAAAAAAAAAAAtwdW50YWplX2RpYQAAAAAHAAAAAAAAAAAAAAAIaW50ZW50b3MAAAAEAAAAAAAAAAAAAAAHZmluX2RpYQAAAAABAAAAAAAAAAAAAAAGZWZlY3RvAAAAAAfQAAAABkVmZWN0bwAAAAAAAAAAAAAAAAAKYmxvcXVlYWRvcwAAAAAD6gAAAAQAAAAAAAAAAAAAAAdvZmVydGFzAAAAB9AAAAAKT2ZlcnRhc0RpYQAAAAAAAAAAAAI=",
        "AAAAAQAAADhSZXN1bHRhZG8gZGV2dWVsdG8gcG9yIGBsYW56YXJgIHkgcHVibGljYWRvIGNvbW8gZXZlbnRvLgAAAAAAAAANUmVzdWx0YWRvVGlybwAAAAAAAAgAAAA+Q2FyYXMgYmxvcXVlYWRhcyBlbiBlc3RlIHRpcm8gKHZhY8OtbyBzaSBubyBzZSBibG9xdWXDsyBuYWRhKS4AAAAAAApibG9xdWVhZG9zAAAAAAPqAAAABAAAAAAAAAADZGlhAAAAAAQAAAAAAAAABmVmZWN0bwAAAAAH0AAAAAZFZmVjdG8AAAAAAAAAAAAHZmluX2RpYQAAAAABAAAAAAAAAAhpbnRlbnRvcwAAAAQAAABKT2ZlcnRhcyBkZSBibG9xdWVvIHBhcmEgZWwgc2lndWllbnRlIHRpcm8gKGBOaW5ndW5hYCBzaSBlbCBkw61hIHRlcm1pbsOzKS4AAAAAAAdvZmVydGFzAAAAB9AAAAAKT2ZlcnRhc0RpYQAAAAAAAAAAAAtwdW50YWplX2RpYQAAAAAHAAAAAAAAAAV2YWxvcgAAAAAAAAQ=",
        "AAAAAQAAAC5UaXJvIHBlbmRpZW50ZSBkZSB1bmEgY2FkZW5hIGRlIHBhcmVzL2ltcGFyZXMuAAAAAAAAAAAADVRpcm9QZW5kaWVudGUAAAAAAAACAAAAGmB0cnVlYCBzaSBlbCB2YWxvciBlcyBwYXIuAAAAAAADcGFyAAAAAAEAAAAXVmFsb3IgZGVsIHRpcm8gKDEuLj02KS4AAAAABXZhbG9yAAAAAAAABA==",
        "AAAABAAAAAAAAAAAAAAACUVycm9yRGFkbwAAAAAAAAkAAAArRWwganVnYWRvciB5YSB1c8OzIHN1cyA1IGludGVudG9zIGRlbCBkw61hLgAAAAALU2luSW50ZW50b3MAAAAAAQAAADVFbCBkw61hIHRlcm1pbsOzIGFudGVzIGRlIHRpZW1wbyBwb3IgdHJlcyA2IHNlZ3VpZG9zLgAAAAAAAAxEaWFUZXJtaW5hZG8AAAACAAAAJ0VsIHZhbG9yIGRlbCBkYWRvIGVzdMOhIGZ1ZXJhIGRlIDEuLj02LgAAAAAQVGlyb0Z1ZXJhRGVSYW5nbwAAAAMAAAAhRWwgZMOtYSBjYWxjdWxhZG8gbm8gY2FiZSBlbiB1MzIuAAAAAAAAD0RpYUZ1ZXJhRGVSYW5nbwAAAAAEAAAAHkxhIHN1bWEvcHVudGFqZSBkZXNib3Jkw7MgaTY0LgAAAAAADkRlc2JvcmRhbWllbnRvAAAAAAAFAAAASEVzdGFkbyBpbnRlcm5vIGluY29uc2lzdGVudGUgKHBvciBlamVtcGxvLCB1biBkw61hIGNlcnJhZG8gbWFsIG1hcmNhZG8pLgAAAA5Fc3RhZG9JbnZhbGlkbwAAAAAABgAAAExTZSBwaWRpw7MgYmxvcXVlYXIgc2luIG9mZXJ0YXMgdmlnZW50ZXMgKGludGVudG8gMSwgZMOtYSBudWV2byBvIHRlcm1pbmFkbykuAAAAE0Jsb3F1ZW9Ob0Rpc3BvbmlibGUAAAAABwAAAIZMYSBlbGVjY2nDs24gZGUgYmxvcXVlbyBubyBjb3JyZXNwb25kZSBhIGxhcyBvZmVydGFzIChjb21iaW5hIG9mZXJ0YXMsCm7Dum1lcm9zIG5vIG9mcmVjaWRvcywgZHVwbGljYWRvcywgbcOhcyBkZSAyIG8gZnVlcmEgZGUgMS4uPTYpLgAAAAAAD0Jsb3F1ZW9JbnZhbGlkbwAAAAAIAAAAhkVsIG5vbWJyZSBubyBlcyB2w6FsaWRvOiB2YWPDrW8sIGRlIG3DoXMgZGUgMjQgYnl0ZXMsIGNvbiBjYXJhY3RlcmVzIGRlCmNvbnRyb2wsIGNvbiBlc3BhY2lvcyBhbCBpbmljaW8gbyBhbCBmaW5hbCwgbyBxdWUgbm8gZXMgVVRGLTguAAAAAAAOTm9tYnJlSW52YWxpZG8AAAAAAAk=" ]),
      options
    )
  }
  public readonly fromJSON = {
    lanzar: this.txFromJSON<Result<ResultadoTiro>>,
        ver_top: this.txFromJSON<Array<EntradaTop>>,
        ver_estado: this.txFromJSON<Result<EstadoDia>>,
        ver_jugador: this.txFromJSON<Result<Stats>>,
        ver_nombres: this.txFromJSON<Array<string>>,
        poner_nombre: this.txFromJSON<Result<void>>
  }
}