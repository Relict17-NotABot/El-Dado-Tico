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
 */
export async function lanzar(
  jugador: string,
  bloquear: number[],
  alPaso: (paso: PasoEnvio) => void,
): Promise<ResultadoTiro> {
  const tx = await cliente(jugador).lanzar({ jugador, bloquear });
  // Si la simulación ya da un error del contrato, no se pide firma.
  desenvolver(tx.result);
  alPaso("firma");
  const enviado = await tx.signAndSend({
    signTransaction: async (xdr, opts) => {
      const firmado = await firmar(xdr, opts);
      alPaso("enviando");
      return firmado;
    },
    watcher: {
      onSubmitted: () => alPaso("confirmando"),
      onProgress: () => alPaso("confirmando"),
    },
  });
  return desenvolver(enviado.result);
}
