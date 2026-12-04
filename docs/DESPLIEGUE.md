# Despliegue en Stellar Testnet

Registro del despliegue de la Fase 6. Este archivo no contiene claves: las identidades
(`deployer`, `jugador1`, `jugador2`) viven en la configuración del Stellar CLI, fuera del repo,
y aquí solo aparecen sus direcciones públicas.

## Redespliegue del 2026-12-04 (Fase 7, tercero): nombre visible

Añade `poner_nombre(jugador, nombre)` y `ver_nombres(jugadores)`, la clave persistente
`Nombre(Address)` y el error `NombreInvalido = 9`. Mantiene las reglas del 1 y del top con 0.
Contrato nuevo, top vacío. **Este es el contrato que usa el frontend.**

| Dato | Valor |
|---|---|
| Fecha | 2026-12-04, ~00:25 hora de Costa Rica |
| Contrato | `CAEVOKICGLABDM7QADZPNU7354WBWFUFXIONJIPRB3GSEDTKWX53YTJD` (alias del CLI: `dado_tico`) |
| Hash del wasm | `ac40d27c038376219a514b795e282dcf314f267ae2221c3b978e2c2bc26ff537` (22.096 bytes) |
| TTL | Instancia hasta el ledger 9.178.385 y wasm hasta 9.178.386 (`./scripts/desplegar.sh`) |
| Explorador | <https://stellar.expert/explorer/testnet/contract/CAEVOKICGLABDM7QADZPNU7354WBWFUFXIONJIPRB3GSEDTKWX53YTJD> |

Prueba de humo: `poner_nombre(jugador2, "Jugador Dos")` → `null`; `" mal"` →
`Error(Contract, #9)`; `ver_nombres([jugador2, jugador1])` → `["Jugador Dos", ""]`. Desde el
frontend (código real de `web/src/api.ts`, firmando con el CLI) se guardó el nombre de `jugador1`
y se jugaron los días completos de `jugador1` (cerró con 56 tras un 1 → 6 de jackpot) y `jugador2`
(1 en el quinto tiro → 0). `ver_top` → `[{jugador1, 56}, {jugador2, 0}]`.

### Recursos: margen antes de firmar

Con este contrato apareció un fallo que ya existía: algunos tiros terminaban `FAILED` en la red con
`resource_limit_exceeded` ("operation byte-write resources exceeds amount specified", 888 bytes
escritos contra 828 reservados). El dado sale de `env.prng()`, así que el número de la simulación
no es el de la ejecución real, y otro camino de reglas escribe más bytes (o toca el `Top`). El
SDK no trae `returnValue` para una transacción fallida y terminaba en "Cannot read properties of
undefined (reading 'switch')". El frontend ahora sube instrucciones (×1,5) y bytes de escritura
(+3.000), incluye siempre la clave `Top` en el footprint y firma esa transacción ajustada.

## Redespliegue del 2026-12-03 (Fase 7, segundo): el top admite jugadores con 0

Cualquier jugador que cierra su día entra al top aunque tenga `mejor = 0` (antes solo entraba
cuando `mejor` subía). Incluye también la regla del 1 con puntos en riesgo (sección siguiente).
Contrato nuevo, top vacío. Ya no lo usa el frontend.

| Dato | Valor |
|---|---|
| Fecha | 2026-12-03, ~22:52 hora de Costa Rica |
| Contrato | `CBD2J5AIDY5MECHRQFR3OCP5LTFNFASLXF6RYJDU6Y7IYVW6T7Q7SC5N` (alias del CLI: `dado_tico`) |
| Hash del wasm | `9d253a7ea19c2ee88a16684301cd57ff04336f732806fd9cba6c37896af1ea8d` (19.310 bytes) |
| TTL | Instancia hasta el ledger 9.177.261 y wasm hasta 9.177.262 (`./scripts/desplegar.sh`) |
| Explorador | <https://stellar.expert/explorer/testnet/contract/CBD2J5AIDY5MECHRQFR3OCP5LTFNFASLXF6RYJDU6Y7IYVW6T7Q7SC5N> |

Prueba de humo: día completo de `jugador1`: 6 → 6, 3 → 9, 3 (par de impares −9) → 0, 4 → 4 y un
1 en el quinto tiro (`Uno(4)`, se pierden ya) → **0**, `fin_dia`. `ver_top` →
`[{jugador1, mejor: 0}]`: entra con 0.

## Redespliegue del 2026-12-03 (Fase 7, primero): regla del 1 con puntos en riesgo

Al probar el frontend se pidió cambiar la regla del 1: ahora deja los puntos en riesgo y solo se
pierden si el siguiente tiro no es 6 (ver el README). Es un contrato nuevo, con dirección nueva
y el top vacío. Quedó reemplazado por el segundo redespliegue (arriba); sigue en Testnet sin uso.

| Dato | Valor |
|---|---|
| Fecha | 2026-12-03, ~22:55 hora de Costa Rica |
| Contrato | `CBNND7AZBAYRE4FVP57CKDAB45MMR4T76RVTMQRYO2EY5VGR7IYBLYFG` |
| Hash del wasm | `a3e984e0700f587bf690686e2ca04f9a5bb6a428987b5c774407d3bef245bf26` (19.120 bytes) |
| Transacción de despliegue | [`ddcfe1e6…c79d`](https://stellar.expert/explorer/testnet/tx/ddcfe1e6f5f422419cba4fb4cac53b0bce9329e588d449707754c2a371abc79d) |
| TTL | Instancia hasta el ledger 9.177.206 y wasm hasta 9.177.207 (`./scripts/desplegar.sh`) |
| Explorador | <https://stellar.expert/explorer/testnet/contract/CBNND7AZBAYRE4FVP57CKDAB45MMR4T76RVTMQRYO2EY5VGR7IYBLYFG> |

Prueba de humo: `ver_top` → `[]`; `lanzar` de `jugador2` sacó un 1 (`Uno(0)`, `zona_peligro: true`).

## Datos del despliegue (Fase 6, contrato anterior)

| Dato | Valor |
|---|---|
| Red | Stellar Testnet (`Test SDF Network ; September 2015`, protocolo 30) |
| Fecha | 2026-12-03, 19:2x hora de Costa Rica (2026-12-04 01:2x UTC) |
| Contrato | `CDAMYMTVC6BJZS6BMJVWUF5CQIERCDTLMLXSMVPFXW3S6QJTVPVXGRU4` |
| Hash del wasm | `208efde912714a66de37c9e1934503ebdab15123dbdd979b5dd5c8cb8c852863` |
| Tamaño del wasm | 18.182 bytes optimizado (20.068 sin optimizar) |
| Transacción de despliegue | [`66aa5cca…7bdc`](https://stellar.expert/explorer/testnet/tx/66aa5cca904133f8a6d0fd15c9b75e6cc8c7732343d9dcd8857296ea82af7bdc) |
| Explorador | <https://stellar.expert/explorer/testnet/contract/CDAMYMTVC6BJZS6BMJVWUF5CQIERCDTLMLXSMVPFXW3S6QJTVPVXGRU4> |
| Herramientas | `stellar` 30.0.1, `soroban-sdk` 30.0.0, perfil `release` con `overflow-checks = true` |

El contrato no tiene administrador. Su `__constructor` no recibe argumentos (guarda la versión en
la instancia), así que el despliegue lo ejecuta solo y no hace falta inicializarlo.

### Identidades (solo direcciones públicas)

| Identidad | Uso | Dirección |
|---|---|---|
| `deployer` | Despliega y paga la extensión del TTL | `GCGVRMG4WNYQSY6YM4MXD33GTN6GVYU2DV46FC4UY7C3CY7THVXH26WL` |
| `jugador1` | Pruebas de humo | `GACPFCH2TOPEAHUGQHV6R4GH4QDTIIDNLJY5R2YFIE5BIRKEV465ZJYC` |
| `jugador2` | Independencia entre jugadores | `GD2EDV7RHQ2QSKE22VVXFZUZOU7RLFP7XGELRZ2A2MFJYRS6Z4UNRMW3` |

Nota: `stellar keys generate --fund` y `stellar keys fund` no lograron conectar con Friendbot
desde este equipo (`error sending request`), aunque el RPC sí respondía. Las cuentas se fondearon
con `curl "https://friendbot.stellar.org/?addr=<dirección pública>"` (respuesta 200).

## Pruebas de humo

Comandos base (`I` = `stellar contract invoke --id dado_tico --network testnet`). Los errores
propios se muestran como `Error(Contract, #n)`: 1 = `SinIntentos`, 7 = `BloqueoNoDisponible`,
8 = `BloqueoInvalido`.

| # | Prueba | Comando (resumido) | Resultado |
|---|---|---|---|
| 1 | Estado de un jugador nuevo | `I --source-account jugador1 -- ver_estado --jugador jugador1` | Vacío: día 20790, 0 intentos, `cadena: Vacia`, `ofertas: Ninguna` ✅ |
| 2 | Top inicial | `I ... -- ver_top` | `[]` ✅ |
| 3 | Bloqueo en el intento 1 | `I ... -- lanzar --jugador jugador1 --bloquear '[3]'` | `Error(Contract, #7)` `BloqueoNoDisponible` ✅ |
| 4 | Intento 1 sin bloqueo | `... --bloquear '[]'` | Valor 1, `Uno(0)`, puntaje 0, ofertas A=2 B=4 par=(6,1) ✅ |
| 5 | Elección no ofrecida | `... --bloquear '[3]'` y `'[2,4]'` (A+B) | Ambas `Error(Contract, #8)` `BloqueoInvalido`; `ver_estado` sigue en 1 intento con las mismas ofertas ✅ |
| 6 | Sin autorización del jugador (ver nota) | Transacción con `--build-only` y `--source-account deployer`, simulada, firmada solo por `deployer` y enviada con `stellar tx send` | Falla: `failed account authentication` para la dirección de `jugador1` en `require_auth` (`Trapped`). No consume intento ✅ |
| 7 | Intentos 2 a 5 de `jugador1` | `lanzar` con `[]`, `[2,1]` (par), `[4]` (A), `[4]` (A) | 5 → 5; 6 → 11; 2 → par de pares 6×2 = 23; 1 → `Uno(23)` → **0**, `fin_dia`. Ningún tiro salió entre los bloqueados ✅ |
| 8 | Sexto intento | `... lanzar --jugador jugador1 --bloquear '[]'` | `Error(Contract, #1)` `SinIntentos` ✅ |
| 9 | Día completo de `jugador2` | `lanzar` con `[]`, `[1]`, `[6]`, `[2]`, `[4,1]` | 5 → 9 → 4×4: 25 → 29 → 4×2: **37**. Bloqueos respetados ✅ |
| 10 | Independencia | `ver_estado` / `ver_jugador` de ambos | Cada uno con sus 5 intentos, su historial y sus stats ✅ |
| 11 | Stats tras cerrar el día | `ver_jugador` | `jugador1`: acumulado 0, mejor 0, `ultimo_dia` 20790. `jugador2`: acumulado 37, mejor 37 ✅ |
| 12 | Top | `ver_top` | `[{jugador2, mejor: 37}]` (ver nota) ✅ |
| 13 | Tres seises | — | No salieron por azar; está cubierto por las pruebas unitarias y de integración |

**Nota sobre la prueba 6.** La primera vez se probó como dice la guía: `--source-account deployer`
con `--jugador jugador1`. La llamada **tuvo éxito** y consumió el intento 2 de `jugador1` (salió
un 5). No es un fallo del contrato: el CLI tiene la clave de `jugador1` en su almacén local y
firmó por su cuenta la autorización de `jugador1`, así que `require_auth` recibió una firma
válida. `--auth-mode enforce` no sirve para transacciones nuevas. La prueba correcta se hizo
construyendo la transacción sin esa firma (`--build-only` → `stellar tx simulate` →
`stellar tx sign --sign-with-key deployer` → `stellar tx send`), y ahí el contrato la rechazó.

**Nota sobre la prueba 12.** `jugador1` no aparece en el top: su día cerró con 0 por el 1 del
quinto intento. Por diseño, el top solo se actualiza cuando `mejor` sube, así que un jugador con
`mejor = 0` no entra.

**Red.** Hubo dos respuestas vacías pasajeras del RPC durante las pruebas; se reintentó con
espera y ningún intento se consumió dos veces.

## TTL del contrato desplegado

Extensión hecha el 2026-12-03, 19:32 hora de Costa Rica (2026-12-04 01:32 UTC), pagada por
`deployer`. El máximo de Testnet es `max_entry_ttl` = 3.110.400 ledgers (consultado con
`stellar network settings`); se pidieron 3.110.000 para no pasarse (~180 días a 5 s por ledger).

| Entrada | Comando | Vive hasta el ledger |
|---|---|---|
| Instancia del contrato | `stellar contract extend --id dado_tico --ledgers-to-extend 3110000 --durability persistent --source-account deployer --network testnet` | 9.174.859 ([tx](https://stellar.expert/explorer/testnet/tx/b357dccb442cc6ed9f0e300199427ca353ceda43ca2d6cc090bfd8c340d1bc3f)) |
| Código wasm | `stellar contract extend --wasm-hash 208efde9…2863 --ledgers-to-extend 3110000 --durability persistent --source-account deployer --network testnet` | 9.174.860 ([tx](https://stellar.expert/explorer/testnet/tx/f9e76aabd5ae3183305f0495e1e4055572c09571ed6a631ceb10b6773b5cd516)) |

Esto cubre **solo el contrato en sí** (instancia y código). Los datos del juego manejan su propio
TTL desde el contrato:

- `temporary` (`Dia(jugador, dia)`): se extiende a ~2 días en cada tiro.
- `persistent` (`Jugador(jugador)` y `Top`): se extiende a ~30 días en cada escritura, sin pasar
  de `max_ttl()`.
- La instancia también se renueva a ~30 días en cada escritura persistente, así que mientras
  haya partidas no depende solo de esta extensión manual.

## Si Testnet se reinicia

Testnet se reinicia cada cierto tiempo y borra los contratos. Si el contrato desaparece:

1. Fondear de nuevo la identidad `deployer` (ver la nota de Friendbot arriba).
2. Ejecutar `./scripts/desplegar.sh`.
3. Actualizar la dirección del contrato en el `README.md` y en este archivo.
