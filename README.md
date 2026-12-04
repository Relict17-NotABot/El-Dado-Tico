# El Dado Tico — Pura Vida Arcade

Minijuego de dados **on-chain** en Stellar Testnet: un contrato Soroban (Rust, `soroban-sdk` 30.0.0)
guarda las reglas, los tiros, las rachas y el top 10, y un frontend web (Vite + TypeScript) permite
jugar desde el navegador con la wallet Varial (antes Freighter).

| | |
|---|---|
| 🎲 **Jugar** | <https://relict17-notabot.github.io/El-Dado-Tico/> |
| 📜 **Contrato** | `CAEVOKICGLABDM7QADZPNU7354WBWFUFXIONJIPRB3GSEDTKWX53YTJD` |
| 🔎 **Explorador** | <https://stellar.expert/explorer/testnet/contract/CAEVOKICGLABDM7QADZPNU7354WBWFUFXIONJIPRB3GSEDTKWX53YTJD> |
| 🌐 **Red** | Stellar Testnet (`Test SDF Network ; September 2015`) |
| 📦 **Código** | <https://github.com/Relict17-NotABot/El-Dado-Tico> |

Desplegado el 4 de diciembre de 2026 (hora de Costa Rica). Detalles del despliegue, pruebas de
humo y TTL en [docs/DESPLIEGUE.md](docs/DESPLIEGUE.md).

## Cómo jugar

1. Instala la extensión **Varial** (el nuevo nombre de Freighter): <https://freighter.app>.
2. Crea tu cuenta y cambia la red a **Testnet**: toca el nombre de la cuenta (**Account 1 ⌄**) →
   engranaje ⚙️ → **Network** → en **Current Network** elige **Testnet**.
3. Abre el juego y toca **Conectar wallet**. Si tu cuenta no existe en Testnet, la página ofrece
   **Pedir fondos de prueba** (Friendbot; el XLM de prueba no vale nada).
4. Lanza el dado. Cada tiro es una transacción que firmas en la wallet; el valor y el efecto salen
   solo del resultado confirmado por el contrato.
5. Opcional: en **Tu nombre** elige cómo apareces en el top (hasta 24 bytes; se guarda en el
   contrato y cuesta una firma). Sin nombre se muestra tu dirección abreviada.

### Reglas en corto

- **5 tiros por día**. El día cambia a la **medianoche de Costa Rica** (UTC−6).
- **Par de pares**: dos pares seguidos multiplican y **suman**. **Par de impares**: multiplican y
  **restan** (el puntaje nunca baja de 0).
- **Sale 1**: tus puntos del día quedan **en riesgo**. Si el siguiente tiro es **6**, los salvas y
  ganas el **jackpot de +50**. Si no, se pierden.
- **Escalerita** ascendente `n, n+1, n+2`: suma el producto de los tres (`4, 5, 6` → +120).
- **Tres 6 seguidos**: pierdes el día y la racha.
- **Bloqueos**: del tiro 2 al 4 puedes bloquear caras con una oferta (A, B o el par).
- **Racha**: si juegas días seguidos, el puntaje de cada día se acumula. El **top 10** ordena por
  la mejor racha; entras al cerrar tu primer día (aunque sea con 0).

## Frontend (`web/`)

Vite + TypeScript sin framework, sin librerías de animación. Diseño "Carreta" (colores de carreta
pintada costarricense).

- **Wallet**: `@stellar/freighter-api` 6 (funciona con Varial). Estados: sin extensión, sin
  conectar, red equivocada (con instrucciones), cuenta sin fondos (Friendbot) y juego.
- **Contrato**: bindings TypeScript generados con `stellar contract bindings typescript` contra el
  contrato desplegado (`web/src/contrato/`). Lecturas por simulación (sin firma); `lanzar` se
  simula, lo firma la wallet y se espera la confirmación ("Firma en tu wallet", "Enviando",
  "Confirmando"). Antes de firmar se reserva **margen de recursos** (más instrucciones y bytes de
  escritura, y la clave `Top` en el footprint): el dado sale de `env.prng()` y la ejecución real
  no coincide con la simulación, así que con los recursos justos la red rechazaba algunos tiros
  (`resource_limit_exceeded`). Tras cada tiro se refrescan estado y top en segundo plano; el top también cada 30 s.
- **Errores**: los 9 códigos de `ErrorDado` tienen mensaje en español; firma rechazada y red caída
  se distinguen y no consumen el tiro.
- **Dopamina**: dado 3D en CSS que aterriza en la cara confirmada, rueda que gira, sellos de combo
  que caen como estampa, contador que sube, confeti y sacudida en los combos grandes, **modo
  peligro** en rojo con sirena tras un 1, pantalla de fin de día con puesto en el top y cuenta
  regresiva a la medianoche de Costa Rica, y sonidos sintetizados con Web Audio (botón 🔊 para
  silenciar). La **escalerita** y el **jackpot** traen lluvia de monedas ₡ desde arriba.
- **Nombres**: el top muestra el nombre que cada jugador eligió (`ver_nombres`), escapado antes de
  pintarlo en la página.
- **Configuración pública** en `web/.env.production` (`VITE_CONTRACT_ID`, `VITE_RPC_URL`,
  `VITE_NETWORK_PASSPHRASE`). No hay claves en el repo ni en el código.
- **Publicación**: GitHub Actions (`.github/workflows/pages.yml`) prueba, compila y publica en
  GitHub Pages en cada push a `main` que toque `web/`.

## Pruebas

- **Contrato**: 67 pruebas (`cargo test`): tablas por fase, la exhaustiva de las 7.776 secuencias de
  5 tiros, 22 conjuntos de bloqueo, 360 sorteos de ofertas e integración (TTL, top, racha, cierre
  perezoso, tres seises, bloqueos, autorización, nombres).
- **Frontend**: 28 pruebas Vitest de la lógica pura (día de Costa Rica, cuenta regresiva, mapa de
  errores, bloqueos, fases del día, sellos, puntos en riesgo, modo peligro, aviso de día incompleto, lluvia de monedas, nombres y escape de HTML).
- **Testnet**: pruebas de humo de cada despliegue en [docs/DESPLIEGUE.md](docs/DESPLIEGUE.md),
  incluida una transacción sin la firma del jugador que el contrato rechaza en `require_auth`.

## Reglas del contrato (detalle)

- Cada jugador (`Address`) tiene **5 intentos por día**.
- El día se calcula como `(timestamp_del_ledger − 6 h) / 86400`, así que reinicia a la
  **medianoche de Costa Rica** (UTC−6).
- Cada intento es un tiro `1..=6` con `env.prng()`. El puntaje del día nunca baja de 0
  (aritmética `i64` checked/saturating).
- **Prioridad por tiro** (solo aplica la primera que corresponda):
  1. Tres 6 seguidos. 2. Sale 1. 3. Jackpot. 4. Escalerita. 5. Pares/impares.
- Antes de las reglas, un **paso común** consume el intento, cuenta los 6 seguidos (+1 con un 6,
  0 con cualquier otro) y consume la zona de peligro.
- **Tres 6 seguidos** (Fase 3): el puntaje del día y el acumulado de racha pasan a 0 y el día
  termina de inmediato; el resto del día `lanzar` devuelve `DiaTerminado`. El `mejor` no se toca.
  El día cuenta como jugado (`ultimo_dia = hoy`), así que la racha sigue desde 0 mañana. El 6 del
  jackpot también cuenta: `1, 6, 6, 6` pierde el día.
- **Sale 1** (Fase 3, ajustada en la Fase 7): los puntos del día quedan **en riesgo** (no se
  tocan todavía), la cadena se limpia y se activa la **zona de peligro**. Consume el intento, pero
  no se pierden los restantes. Si el siguiente tiro **no** es 6, los puntos en riesgo se pierden
  (el puntaje pasa a 0) y ese tiro se evalúa normal: `4, 4, 1, 3` → 3. Un 1 en el **quinto** tiro
  los pierde ya (no queda tiro para salvarlos), y si el día queda sin terminar tras un 1, el cierre
  perezoso los cuenta como perdidos.
- **Jackpot** (Fase 3): un 6 justo después de un 1 **salva los puntos en riesgo** y suma **+50**
  (`JACKPOT`): `4, 4, 1, 6` → 70. Ese 6 no empieza cadena. La zona de peligro dura un solo tiro:
  otro 1 la reactiva (sobre 0, porque ese 1 ya hizo perder los anteriores); cualquier otro valor
  la consume y se evalúa normal (`1, 3, 6` → 9, sin jackpot).
- **Escalerita** (Fase 4): si los dos tiros previos del historial y el actual son **ascendentes y
  consecutivos** (`n, n+1, n+2`), el tiro suma `n × (n+1) × (n+2)` **en lugar de** su valor.
  Solo cuentan las ascendentes: `6, 5, 4` o `2, 4, 6` no son escalerita.
  - El historial (`penultimo`, `ultimo`) guarda los dos últimos tiros reales desde la última
    escalerita, incluidos los resueltos por el 1 y el jackpot (`1, 2, 3` sí es escalerita).
  - Tras una escalerita se limpian la cadena y el historial: hacen falta tres tiros nuevos para
    otra (`3, 4, 5, 6` da una sola). El contador de seises **no** se limpia.
  - Ejemplos: `2, 3, 4` → 29; `4, 5, 6` → 129; `1, 6, 4, 5, 6` → 179 (jackpot y escalerita).
- **Cadenas de pares e impares** (Fase 2):
  - Sin tiro pendiente: el tiro suma su valor y queda pendiente.
  - Mismo tipo de paridad que el pendiente: se completa el par y la cadena se vacía.
    Pares **suman** `anterior × actual`; impares **restan** `anterior × actual`. El valor del tiro
    que completa el par no se suma aparte.
  - Paridad distinta: el tiro empieza cadena nueva, suma su valor y queda pendiente.
  - El producto es solo contra el tiro anterior, nunca acumulado.
  - Ejemplo: `2, 4, 6, 4` → `+2, +8, +6, +24` = 40. Ejemplo: `3, 5` → `+3, −15` → 0 (piso).
- Máximo posible de un día (prueba exhaustiva de las 7.776 secuencias): **179**, por dos caminos:
  `1, 6, 4, 5, 6` → 0, 50, 54, 59, 179 y `4, 5, 6, 1, 6` → 4, 9, 129, 129 en riesgo, 179.
  Ningún día tiene dos escaleritas.
- El **quinto intento cierra el día** (o antes, con tres 6). Un sexto intento falla con
  `ErrorDado::SinIntentos`. Contadores y banderas viven en el `EstadoDia` de cada día.
- Al cerrar el día:
  - si el día cerrado anterior fue **ayer**: `acumulado += puntaje_dia`;
  - si saltó algún día: `acumulado = puntaje_dia`;
  - `mejor = max(mejor, acumulado)`; el top 10 se ordena por `mejor`. Un jugador entra al top al
    cerrar su primer día (también con 0) y vuelve a subir cuando mejora su marca.
  - **Desempate del top**: con el mismo `mejor`, queda primero quien llegó antes a esa marca
    (inserción con `>` estricto). Un jugador con 0 nunca desplaza a uno con puntos.
- **Cierre perezoso**: si el jugador dejó un día sin terminar, ese día se cierra con el puntaje
  que tenía en el primer `lanzar` de un día nuevo. `ver_jugador` ya lo muestra cerrado (solo
  lectura). El cierre es **idempotente**: un día ya cerrado (por ejemplo, por tres 6) no se
  vuelve a contar.

### Bloqueos (Fase 5)

Los bloqueos **no cambian el puntaje**: solo deciden qué caras pueden salir. El máximo del día
sigue siendo 179.

- Tras cada tiro de los intentos 1 a 4 (si el día no terminó), el contrato genera 3 ofertas para
  el **siguiente** tiro, con 4 números distintos:
  - **A**: un número. **B**: otro número. **C**: un par (se puede bloquear uno o los dos).
- Elecciones válidas para `bloquear`: vacía; un número de A, de B o del par; o los dos del par.
  No vale combinar ofertas (A+B, A+par…), números no ofrecidos, duplicados, más de 2 ni fuera de
  1..=6 (`BloqueoInvalido`). Una elección inválida no consume el intento.
- El intento 1 no admite bloqueo y no hay ofertas tras el intento 5 ni tras tres 6
  (`BloqueoNoDisponible`). Las ofertas viven en el `EstadoDia` del día: se consumen en el tiro
  siguiente y no pasan a otro día.
- El tiro se sortea entre las caras no bloqueadas (5 con un bloqueo, 4 con dos). Ejemplo:
  bloquear el 6 justo después de un 1 hace imposible el jackpot.
- Las ofertas se generan con un barajado parcial de Fisher-Yates sobre `env.prng()`
  (`bloqueos::generar_ofertas`, con el sorteo inyectable para las pruebas).

## Funciones públicas

| Función | Devuelve | Descripción |
|---|---|---|
| `lanzar(jugador, bloquear: Vec<u32>)` | `ResultadoTiro` | Requiere la firma del jugador. Aplica el bloqueo, tira, guarda y publica `TiroEvento`. |
| `ver_estado(jugador)` | `EstadoDia` | Intentos, puntaje, cadena, historial y ofertas del día actual. |
| `ver_jugador(jugador)` | `Stats` | Acumulado, mejor, último día cerrado y día activo. |
| `ver_top()` | `Vec<EntradaTop>` | Top 10 por `mejor`, de mayor a menor. |
| `poner_nombre(jugador, nombre: String)` | `()` | Requiere la firma del jugador. Guarda su nombre visible: 1 a 24 bytes UTF-8, sin caracteres de control ni espacios al inicio o al final. |
| `ver_nombres(jugadores: Vec<Address>)` | `Vec<String>` | Nombres de hasta 10 jugadores, en el mismo orden; `""` para quien no eligió uno. |

Evento por cada tiro: `TiroEvento` (`#[contractevent]`), tópicos `("dado_tico", "tiro", jugador)`
y datos `dia, valor, puntaje_dia, intentos, fin_dia, efecto, bloqueados, ofertas`.

`ResultadoTiro.bloqueados` son las caras bloqueadas en ese tiro y `ResultadoTiro.ofertas` las
ofertas para el siguiente. `EstadoDia.ofertas` es `OfertasDia::Ninguna` u
`OfertasDia::Disponibles(Ofertas { a, b, par })`: equivale a un `Option<Ofertas>` por la misma
limitación de `soroban-sdk` 30 explicada abajo para `Cadena`.

`Efecto` indica qué pasó en el tiro (`puntos` es el cambio pedido; el puntaje real tiene piso 0):

| Variante | Campos | Significado |
|---|---|---|
| `InicioCadena` | `(valor, puntos)` | Empieza cadena y suma su valor. |
| `ParPares` | `(anterior, actual, puntos)` | Completa un par de pares: suma el producto. |
| `ParImpares` | `(anterior, actual, puntos)` | Completa un par de impares: `puntos` negativo. |
| `Uno` | `(puntos_en_riesgo)` | Salió un 1: los puntos del día que quedan en riesgo (perdidos si fue el quinto tiro). |
| `Jackpot` | `(puntos_ganados)` | 6 tras un 1: siempre 50. |
| `TresSeises` | `(puntaje_dia_perdido, racha_perdida)` | Se perdió el día y la racha. |
| `Escalerita` | `(puntos)` | `n, n+1, n+2` ascendente: suma el producto. |

`ResultadoTiro.fin_dia` indica que el día terminó (quinto tiro o tres 6). `EstadoDia` expone además
`seises_seguidos`, `zona_peligro`, `cerrado` (día terminado) y el historial de escaleras
`penultimo`/`ultimo` (por ejemplo, con `4, 5` el frontend puede avisar que un 6 hace escalerita).

`EstadoDia.cadena` es `Cadena::Vacia` o `Cadena::Pendiente(TiroPendiente { valor, par })`. Equivale
a un `Option<TiroPendiente>`: se usa un enum porque `soroban-sdk` 30 no genera la conversión XDR de
pruebas (`testutils`) para un `Option<struct propio>` dentro de un `#[contracttype]`.

Errores propios (`#[contracterror]`): `SinIntentos`, `DiaTerminado`, `TiroFueraDeRango`,
`DiaFueraDeRango`, `Desbordamiento`, `EstadoInvalido`, `BloqueoNoDisponible`, `BloqueoInvalido`,
`NombreInvalido`.

## Almacenamiento y TTL

Un día ≈ **17.280 ledgers** (5 s por ledger). Todas las extensiones usan
`extend_ttl(umbral = objetivo / 2, objetivo)` y el objetivo se recorta con
`env.storage().max_ttl()`, así nunca se pide más de lo que permite la red.

| Tipo | Clave → valor | TTL | Por qué |
|---|---|---|---|
| `temporary` | `Dia(Address, u32 dia)` → `EstadoDia` | ~2 días, renovado en cada tiro | Es estado de corta vida y barato. La clave **incluye el número de día**: el reinicio diario nunca depende de que algo expire. Se extiende a 2 días para que no expire a mitad de día (si expirara, el jugador recuperaría intentos). |
| `persistent` | `Jugador(Address)` → `Stats` | ~30 días, renovado en cada escritura | Racha, mejor y el día activo con su puntaje parcial. Guardar `puntaje_activo` aquí permite el cierre perezoso aunque la entrada `temporary` ya haya expirado. |
| `persistent` | `Top` → `Vec<EntradaTop>` | ~30 días, renovado en cada escritura | Ranking acotado a **10 entradas** con inserción ordenada; nunca se guarda a todos los jugadores. Se reescribe cuando un jugador cierra su primer día o mejora su `mejor`. |
| `persistent` | `Nombre(Address)` → `String` | ~30 días, renovado al guardarlo y en cada tiro | Nombre visible del jugador (máximo 24 bytes). |
| `instance` | `Version` → `u32` | ~30 días, renovado en cada escritura persistente | Constantes del contrato; mantiene viva la instancia (y su código) mientras haya actividad. |

## Seguridad

- `jugador.require_auth()` es la primera línea de `lanzar` y de `poner_nombre`.
- Sin `unwrap`/`expect`/`panic!` en el contrato: todos los fallos son `ErrorDado`.
- Aritmética checked/saturating y `overflow-checks = true` en el perfil `release`.
- Sin administrador y sin estructuras sin límite (top máximo 10; estado diario por clave).
- **Limitación de `env.prng()`**: no es una fuente segura para dinero real. Un validador puede
  influir en la semilla y, sobre todo, un contrato que invoque a `lanzar` puede inspeccionar el
  resultado y hacer fallar la transacción para "repetir" un tiro malo (el intento no se consume
  porque la transacción revierte). El juego **no maneja dinero**, así que se acepta este riesgo.

## Estructura

```
contracts/dado-tico/src/
├── lib.rs             # Funciones públicas del contrato
├── tipos.rs           # EstadoDia, Cadena, TiroPendiente, Stats, EntradaTop, DataKey, Efecto, ...
├── reglas.rs          # Lógica pura (sin Env), probada con tiros forzados
├── bloqueos.rs        # Bloqueos puros: ofertas, elección y caras permitidas
├── errores.rs         # Errores propios con #[contracterror]
├── almacenamiento.rs  # Lecturas/escrituras y TTL
└── test.rs            # Pruebas unitarias y de integración
web/
├── index.html
├── .env.production    # Configuración pública (contrato, RPC, red)
└── src/
    ├── contrato/      # Bindings TypeScript generados (no editar a mano)
    ├── api.ts         # Lecturas, lanzar, Friendbot
    ├── wallet.ts      # Freighter / Varial
    ├── logica.ts      # Lógica pura del frontend (+ logica.test.ts)
    ├── efectos.ts     # Dado 3D, sonidos, sellos, confeti
    ├── main.ts        # Interfaz y estados
    └── estilos.css    # Diseño "Carreta"
scripts/desplegar.sh   # Build, deploy y extensión de TTL en Testnet
docs/
├── DESPLIEGUE.md      # Registro de despliegues y pruebas de humo
└── RECOMENDACIONES.md # Mejoras detectadas y su estado
```

## Desarrollo

Contrato (Rust + Stellar CLI 30):

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
stellar contract build
./scripts/desplegar.sh          # despliega en Testnet con la identidad "deployer" del CLI
```

Frontend (Node 22+):

```bash
cd web
npm ci
npm test                        # Vitest
npm run dev                     # http://localhost:5173
npm run build                   # genera web/dist
# Tras un redespliegue: regenerar bindings y actualizar VITE_CONTRACT_ID
stellar contract bindings typescript --contract-id dado_tico --network testnet --output-dir /tmp/b --overwrite
```

## Cambios de reglas durante la Fase 7

Al probar el frontend se ajustó el contrato tres veces (redespliegues del 3 y 4 de diciembre):

1. **El 1 deja los puntos en riesgo** en vez de borrarlos al instante; solo un 6 en el tiro
   siguiente los salva (con jackpot).
2. **El top admite jugadores con 0** al cerrar su día.
3. **Nombre visible**: `poner_nombre` y `ver_nombres` para mostrar un nombre en vez de la dirección.

Los contratos anteriores siguen en Testnet sin uso; el frontend solo usa el actual. Cada
redespliegue empieza con el top vacío.

## Recomendaciones

Estado en [docs/RECOMENDACIONES.md](docs/RECOMENDACIONES.md): la 1 (aviso de día incompleto en el
frontend), la 3 (efecto del 1 con puntos) y la 4 (desempate del top documentado) están aplicadas.
La 2 (`EstadoInvalido` sin uso) y la 5 (consulta `version()`) quedan como mejoras futuras porque
cambian la interfaz del contrato.
