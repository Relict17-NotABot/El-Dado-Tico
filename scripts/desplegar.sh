#!/usr/bin/env bash
# Despliega "El Dado Tico" en Stellar Testnet: build, deploy y extensión del TTL.
#
# Uso (desde cualquier carpeta del repo):
#   ./scripts/desplegar.sh                      # usa la identidad "deployer"
#   IDENTIDAD=otra ./scripts/desplegar.sh       # otra identidad del CLI
#
# Requisitos:
#   - Stellar CLI (probado con 30.0.1) y Rust con el target wasm32v1-none.
#   - Una identidad con fondos en Testnet, guardada en la configuración del CLI
#     (fuera del repo). Por ejemplo:
#       stellar keys generate deployer --network testnet --fund
#     Si Friendbot falla desde el CLI, se puede fondear con:
#       curl "https://friendbot.stellar.org/?addr=$(stellar keys address deployer)"
#
# El script nunca imprime ni guarda claves: solo usa la identidad por nombre.
# Al terminar muestra la dirección del contrato (C...); actualízala en el README
# y en docs/DESPLIEGUE.md. Testnet se reinicia periódicamente: si el contrato
# desaparece, basta con volver a ejecutar este script.

set -euo pipefail

RED="${RED:-testnet}"
IDENTIDAD="${IDENTIDAD:-deployer}"
ALIAS="${ALIAS:-dado_tico}"
# Máximo de Testnet: max_entry_ttl = 3.110.400 ledgers (~180 días).
# Se pide un poco menos para no pasarse. Consultar con: stellar network settings
LEDGERS_A_EXTENDER="${LEDGERS_A_EXTENDER:-3110000}"

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ"

echo "== 1/3 Build de producción"
stellar contract build
WASM="$(ls target/wasm32v1-none/release/*.wasm | head -n 1)"
if [ ! -f "$WASM" ]; then
  echo "No se encontró el .wasm compilado" >&2
  exit 1
fi
echo "Wasm: $WASM ($(wc -c < "$WASM") bytes)"

echo "== 2/3 Despliegue en $RED con la identidad '$IDENTIDAD'"
CONTRATO="$(stellar contract deploy \
  --wasm "$WASM" \
  --source-account "$IDENTIDAD" \
  --network "$RED" \
  --alias "$ALIAS" | tail -n 1)"
echo "Contrato: $CONTRATO"

echo "== 3/3 Extensión del TTL de la instancia y del wasm ($LEDGERS_A_EXTENDER ledgers)"
stellar contract extend \
  --id "$CONTRATO" \
  --ledgers-to-extend "$LEDGERS_A_EXTENDER" \
  --durability persistent \
  --source-account "$IDENTIDAD" \
  --network "$RED" \
  --ttl-ledger-only
stellar contract extend \
  --wasm "$WASM" \
  --ledgers-to-extend "$LEDGERS_A_EXTENDER" \
  --durability persistent \
  --source-account "$IDENTIDAD" \
  --network "$RED" \
  --ttl-ledger-only

echo
echo "Listo. Contrato: $CONTRATO"
echo "Explorador: https://stellar.expert/explorer/$RED/contract/$CONTRATO"
