// Configuración pública (ver web/.env.production). Nunca hay claves aquí.
export const CONFIG = {
  contractId: import.meta.env.VITE_CONTRACT_ID,
  rpcUrl: import.meta.env.VITE_RPC_URL,
  networkPassphrase: import.meta.env.VITE_NETWORK_PASSPHRASE,
  friendbot: "https://friendbot.stellar.org/",
  explorador: "https://stellar.expert/explorer/testnet",
};
