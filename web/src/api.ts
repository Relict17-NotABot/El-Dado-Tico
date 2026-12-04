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
  return desenvolver(await resultadoConfirmado(enviado));
}

type Enviado = {
  result: unknown;
  sendTransactionResponse?: { hash: string };
};

/**
 * A veces el RPC entrega la transacción confirmada sin `returnValue` y el SDK
 * falla con "Cannot read properties of undefined (reading 'switch')". El tiro
 * ya quedó en el ledger: se vuelve a pedir la transacción por su hash y se lee
 * el resultado con la especificación del contrato.
 */
async function resultadoConfirmado(enviado: Enviado): Promise<Parameters<typeof desenvolver<ResultadoTiro>>[0]> {
  try {
    return enviado.result as Parameters<typeof desenvolver<ResultadoTiro>>[0];
  } catch (e) {
    const hash = enviado.sendTransactionResponse?.hash;
    if (!hash) throw e;
    const spec = cliente().spec;
    for (let intento = 0; intento < 10; intento++) {
      const tx = await servidor.getTransaction(hash);
      if (tx.status === rpc.Api.GetTransactionStatus.SUCCESS && tx.returnValue) {
        return spec.funcResToNative("lanzar", tx.returnValue);
      }
      if (tx.status === rpc.Api.GetTransactionStatus.FAILED) break;
      await new Promise((ok) => setTimeout(ok, 1500));
    }
    throw new TiroSinResultado();
  }
}

/** El tiro se envió, pero no se pudo leer su resultado: hay que recargar el estado. */
export class TiroSinResultado extends Error {
  constructor() {
    super("Tu tiro se registró, pero Testnet no devolvió el resultado. Recargamos tu estado.");
  }
}
