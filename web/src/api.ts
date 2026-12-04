// Conversación con el contrato usando los bindings generados (src/contrato).
import { Address, Client, ErrorDado, SorobanDataBuilder, Transaction, TransactionBuilder, rpc, xdr, type EntradaTop, type EstadoDia, type ResultadoTiro, type Stats } from "./contrato";
import { CONFIG } from "./config";
import { firmar } from "./wallet";

const servidor = new rpc.Server(CONFIG.rpcUrl);

function cliente(publicKey?: string): Client {
  return new Client({
    contractId: CONFIG.contractId,
    networkPassphrase: CONFIG.networkPassphrase,
    rpcUrl: CONFIG.rpcUrl,
    publicKey,
    signTransaction: firmar,
    errorTypes: ErrorDado,
  });
}

/** Error con el texto del contrato (`SinIntentos`…) o de la red. */
export class ErrorContrato extends Error {}

function desenvolver<T>(r: { isErr(): boolean; unwrap(): T; unwrapErr(): { message: string } }): T {
  if (r.isErr()) throw new ErrorContrato(r.unwrapErr().message);
  return r.unwrap();
}

// ---------- Lecturas (simulación, sin firma) ----------

export async function verEstado(jugador: string): Promise<EstadoDia> {
  const tx = await cliente().ver_estado({ jugador });
  return desenvolver(tx.result);
}

export async function verJugador(jugador: string): Promise<Stats> {
  const tx = await cliente().ver_jugador({ jugador });
  return desenvolver(tx.result);
}

export async function verTop(): Promise<EntradaTop[]> {
  const tx = await cliente().ver_top();
  return tx.result;
}

/** `true` si la cuenta existe en Testnet (tiene fondos). */
export async function cuentaExiste(direccion: string): Promise<boolean> {
  try {
    await servidor.getAccount(direccion);
    return true;
  } catch {
    return false;
  }
}

/** Fondea la cuenta con Friendbot (solo Testnet). */
export async function pedirFondos(direccion: string): Promise<void> {
  const r = await fetch(`${CONFIG.friendbot}?addr=${encodeURIComponent(direccion)}`);
  if (!r.ok && !(await cuentaExiste(direccion))) throw new Error(`Friendbot respondió ${r.status}`);
}

// ---------- Escritura ----------

export type PasoEnvio = "firma" | "enviando" | "confirmando";

/**
 * Lanza el dado: simula, pide la firma a la wallet, envía y espera la
 * confirmación. El valor y el efecto salen SOLO del resultado confirmado.
 *
 * El envío y la espera se hacen a mano (no con `signAndSend`): a veces el RPC
 * de Testnet entrega la transacción confirmada sin `returnValue`, y el SDK
 * falla con "Cannot read properties of undefined (reading 'switch')" aunque el
 * tiro ya esté en el ledger. Aquí se consulta por hash hasta tener el valor.
 */
export async function lanzar(
  jugador: string,
  bloquear: number[],
  alPaso: (paso: PasoEnvio) => void,
): Promise<ResultadoTiro> {
  const c = cliente(jugador);
  const tx = await c.lanzar({ jugador, bloquear });

  // 1. Simulación: si el contrato ya rechaza el tiro, no se pide firma.
  let simulado;
  try {
    simulado = tx.result;
  } catch (e) {
    const sim = tx.simulation;
    if (sim && rpc.Api.isSimulationError(sim)) throw new ErrorContrato(sim.error);
    throw e;
  }
  desenvolver(simulado);

  return desenvolver(await firmarEnviarYEsperar(c, tx, jugador, "lanzar", alPaso));
}

/**
 * El dado sale de `env.prng()`: en la ejecución real sale otro número que en
 * la simulación, y el camino puede escribir más bytes o tocar el top (tres 6
 * antes del quinto tiro cierran el día). Con los recursos justos de la
 * simulación la red rechazaba el tiro con `resource_limit_exceeded`, y el SDK
 * terminaba en "Cannot read properties of undefined (reading 'switch')".
 * Aquí se reserva margen y se incluye siempre la clave `Top` en el footprint.
 */
function conMargenDeRecursos(built: Transaction): Transaction {
  const ext = built.toEnvelope().v1().tx().ext();
  if (ext.switch() !== 1) return built;
  const datos = ext.sorobanData();
  const recursos = datos.resources();

  const claveTop = xdr.LedgerKey.contractData(
    new xdr.LedgerKeyContractData({
      contract: new Address(CONFIG.contractId).toScAddress(),
      key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Top")]),
      durability: xdr.ContractDataDurability.persistent(),
    }),
  );
  const igual = (k: xdr.LedgerKey) => k.toXDR("base64") === claveTop.toXDR("base64");
  const soloLectura = recursos.footprint().readOnly().filter((k) => !igual(k));
  const lecturaEscritura = recursos.footprint().readWrite().filter((k) => !igual(k));
  lecturaEscritura.push(claveTop);

  const nuevos = new SorobanDataBuilder(datos)
    .setFootprint(soloLectura, lecturaEscritura)
    .setResources(
      Math.ceil(recursos.instructions() * 1.5),
      recursos.diskReadBytes(),
      recursos.writeBytes() + 3_000,
    )
    .setResourceFee(datos.resourceFee().toBigInt() * 2n + 100_000n)
    .build();
  return TransactionBuilder.cloneFrom(built, { sorobanData: nuevos, timebounds: undefined })
    .setTimeout(300)
    .build();
}

/**
 * Firma con la wallet, envía y espera la confirmación por hash. No se usa
 * `tx.sign()` del SDK porque vuelve a poner los recursos justos de la
 * simulación y borra el margen.
 */
async function firmarEnviarYEsperar(
  c: Client,
  tx: { built?: Transaction },
  jugador: string,
  metodo: string,
  alPaso: (paso: PasoEnvio) => void,
) {
  if (!tx.built) throw new Error("La transacción no se pudo preparar.");
  const preparada = conMargenDeRecursos(tx.built);

  alPaso("firma");
  const { signedTxXdr } = await firmar(preparada.toXDR(), {
    networkPassphrase: CONFIG.networkPassphrase,
    address: jugador,
  });
  if (!signedTxXdr) throw new Error("La wallet no devolvió la transacción firmada.");
  const firmada = TransactionBuilder.fromXDR(signedTxXdr, CONFIG.networkPassphrase);

  alPaso("enviando");
  const envio = await servidor.sendTransaction(firmada);
  if (envio.status === "ERROR" || envio.status === "TRY_AGAIN_LATER") {
    throw new Error(`Testnet rechazó el envío (${envio.status}). Vuelve a intentarlo.`);
  }

  alPaso("confirmando");
  return esperarResultado(c, envio.hash, metodo);
}

/** Guarda el nombre visible del jugador en el contrato (requiere firma). */
export async function ponerNombre(jugador: string, nombre: string, alPaso: (paso: PasoEnvio) => void): Promise<void> {
  const c = cliente(jugador);
  const tx = await c.poner_nombre({ jugador, nombre });
  let simulado;
  try {
    simulado = tx.result;
  } catch (e) {
    const sim = tx.simulation;
    if (sim && rpc.Api.isSimulationError(sim)) throw new ErrorContrato(sim.error);
    throw e;
  }
  desenvolver(simulado);
  desenvolver(await firmarEnviarYEsperar(c, tx, jugador, "poner_nombre", alPaso));
}

/** Nombres de hasta 10 jugadores (texto vacío si no eligieron). */
export async function verNombres(jugadores: string[]): Promise<Record<string, string>> {
  if (jugadores.length === 0) return {};
  const tx = await cliente().ver_nombres({ jugadores: jugadores.slice(0, 10) });
  const nombres: Record<string, string> = {};
  tx.result.forEach((nombre, i) => {
    const jugador = jugadores[i];
    if (nombre && jugador) nombres[jugador] = nombre;
  });
  return nombres;
}

async function esperarResultado(c: Client, hash: string, metodo: string) {
  let confirmadaSinValor = 0;
  for (let intento = 0; intento < 40; intento++) {
    try {
      const r = await servidor.getTransaction(hash);
      if (r.status === rpc.Api.GetTransactionStatus.SUCCESS) {
        if (r.returnValue) return c.spec.funcResToNative(metodo, r.returnValue);
        // Confirmada pero el RPC aún no trae el valor: se reintenta un poco.
        if (++confirmadaSinValor >= 6) throw new TiroSinResultado();
      } else if (r.status === rpc.Api.GetTransactionStatus.FAILED) {
        throw new Error("La transacción falló en Testnet. Tu estado se recarga.");
      }
    } catch (e) {
      if (e instanceof TiroSinResultado || (e instanceof Error && e.message.startsWith("La transacción falló"))) throw e;
      // Error de red al consultar: se reintenta.
    }
    await new Promise((ok) => setTimeout(ok, 1500));
  }
  throw new TiroSinResultado();
}

/** El tiro se envió, pero no se pudo leer su resultado: hay que recargar el estado. */
export class TiroSinResultado extends Error {
  constructor() {
    super("Tu tiro se registró, pero Testnet no devolvió el resultado. Recargamos tu estado.");
  }
}
