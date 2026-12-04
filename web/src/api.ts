// Conversación con el contrato usando los bindings generados (src/contrato).
import { Client, ErrorDado, rpc, type EntradaTop, type EstadoDia, type ResultadoTiro, type Stats } from "./contrato";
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

  // 2. Firma en la wallet.
  alPaso("firma");
  await tx.sign({ signTransaction: firmar });
  const firmada = tx.signed;
  if (!firmada) throw new Error("La wallet no devolvió la transacción firmada.");

  // 3. Envío.
  alPaso("enviando");
  const envio = await servidor.sendTransaction(firmada);
  if (envio.status === "ERROR" || envio.status === "TRY_AGAIN_LATER") {
    throw new Error(`Testnet rechazó el envío (${envio.status}). Network: vuelve a lanzar.`);
  }

  // 4. Confirmación: se espera por hash hasta tener el resultado.
  alPaso("confirmando");
  return desenvolver(await esperarResultado(c, envio.hash));
}

async function esperarResultado(c: Client, hash: string) {
  let confirmadaSinValor = 0;
  for (let intento = 0; intento < 40; intento++) {
    try {
      const r = await servidor.getTransaction(hash);
      if (r.status === rpc.Api.GetTransactionStatus.SUCCESS) {
        if (r.returnValue) return c.spec.funcResToNative("lanzar", r.returnValue);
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
