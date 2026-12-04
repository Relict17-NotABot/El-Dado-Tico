// Freighter (API v6): https://docs.freighter.app — todas las funciones
// devuelven `{ ..., error? }` en vez de lanzar.
import {
  getAddress,
  getNetworkDetails,
  isAllowed,
  isConnected,
  requestAccess,
  signTransaction,
} from "@stellar/freighter-api";
import { CONFIG } from "./config";

export class ErrorWallet extends Error {}

/** `true` si la extensión Freighter está instalada. */
export async function hayFreighter(): Promise<boolean> {
  const r = await isConnected();
  return !r.error && r.isConnected;
}

/** Pide acceso (abre Freighter) y devuelve la dirección G… */
export async function conectar(): Promise<string> {
  const r = await requestAccess();
  if (r.error || !r.address) throw new ErrorWallet(r.error?.message ?? "Freighter no devolvió una cuenta.");
  return r.address;
}

/** Dirección si el sitio ya tiene permiso (sin abrir ventanas). */
export async function direccionSilenciosa(): Promise<string | null> {
  if (!(await hayFreighter())) return null;
  const permitido = await isAllowed();
  if (permitido.error || !permitido.isAllowed) return null;
  const r = await getAddress();
  return r.error || !r.address ? null : r.address;
}

/** `true` si Freighter está en la red del contrato (Testnet). */
export async function enRedCorrecta(): Promise<boolean> {
  const r = await getNetworkDetails();
  if (r.error) throw new ErrorWallet(r.error.message);
  return r.networkPassphrase === CONFIG.networkPassphrase;
}

/** Firma un XDR con Freighter; con la forma que espera el cliente del SDK. */
export async function firmar(xdr: string, opts?: { networkPassphrase?: string; address?: string }) {
  const r = await signTransaction(xdr, {
    networkPassphrase: opts?.networkPassphrase ?? CONFIG.networkPassphrase,
    address: opts?.address,
  });
  if (r.error) throw new ErrorWallet(r.error.message ?? "Firma rechazada");
  return { signedTxXdr: r.signedTxXdr, signerAddress: r.signerAddress };
}
