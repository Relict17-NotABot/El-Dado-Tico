# El Dado Tico — Pura Vida Arcade

Contrato Soroban (Rust, `soroban-sdk` 30.0.0) para el minijuego **El Dado Tico** en Stellar Testnet.

Estado actual: **Fase 1** — cada tiro suma su valor; límite de 5 intentos por día, cierre de día
(normal y perezoso), racha acumulada, `mejor`, top 10, consultas y eventos.

## Reglas (Fase 1)

- Cada jugador (`Address`) tiene **5 intentos por día**.
- El día se calcula como `(timestamp_del_ledger − 6 h) / 86400`, así que reinicia a la
  **medianoche de Costa Rica** (UTC−6).
- Cada intento es un tiro `1..=6` con `env.prng()` y **suma su valor** al puntaje del día
  (piso 0, aritmética `i64` checked/saturating).
- El **quinto intento cierra el día**. Un sexto intento falla con `ErrorDado::SinIntentos`.
- Al cerrar el día:
  - si el día cerrado anterior fue **ayer**: `acumulado += puntaje_dia`;
  - si saltó algún día: `acumulado = puntaje_dia`;
  - `mejor = max(mejor, acumulado)`; el top 10 se ordena por `mejor`.
- **Cierre perezoso**: si el jugador dejó un día sin terminar, ese día se cierra con el puntaje
  que tenía en el primer `lanzar` de un día nuevo. `ver_jugador` ya lo muestra cerrado (solo
  lectura).

Las reglas de pares/impares, el 1, el jackpot, los tres 6, la escalerita y los bloqueos llegan en
fases siguientes cambiando solo `reglas::aplicar_tiro`.

## Funciones públicas

| Función | Devuelve | Descripción |
|---|---|---|
| `lanzar(jugador)` | `ResultadoTiro` | Requiere la firma del jugador. Tira, guarda y publica `TiroEvento`. |
| `ver_estado(jugador)` | `EstadoDia` | Intentos y puntaje del día actual. |
| `ver_jugador(jugador)` | `Stats` | Acumulado, mejor, último día cerrado y día activo. |
| `ver_top()` | `Vec<EntradaTop>` | Top 10 por `mejor`, de mayor a menor. |

Evento por cada tiro: `TiroEvento` (`#[contractevent]`), tópicos `("dado_tico", "tiro", jugador)`
y datos `dia, valor, puntaje_dia, intentos, fin_dia, efecto`.

Errores propios (`#[contracterror]`): `SinIntentos`, `DiaTerminado`, `TiroFueraDeRango`,
`DiaFueraDeRango`, `Desbordamiento`, `EstadoInvalido`.

## Almacenamiento y TTL

Un día ≈ **17.280 ledgers** (5 s por ledger). Todas las extensiones usan
`extend_ttl(umbral = objetivo / 2, objetivo)` y el objetivo se recorta con
`env.storage().max_ttl()`, así nunca se pide más de lo que permite la red.

| Tipo | Clave → valor | TTL | Por qué |
|---|---|---|---|
| `temporary` | `Dia(Address, u32 dia)` → `EstadoDia` | ~2 días, renovado en cada tiro | Es estado de corta vida y barato. La clave **incluye el número de día**: el reinicio diario nunca depende de que algo expire. Se extiende a 2 días para que no expire a mitad de día (si expirara, el jugador recuperaría intentos). |
| `persistent` | `Jugador(Address)` → `Stats` | ~30 días, renovado en cada escritura | Racha, mejor y el día activo con su puntaje parcial. Guardar `puntaje_activo` aquí permite el cierre perezoso aunque la entrada `temporary` ya haya expirado. |
| `persistent` | `Top` → `Vec<EntradaTop>` | ~30 días, renovado en cada escritura | Ranking acotado a **10 entradas** con inserción ordenada; nunca se guarda a todos los jugadores. Solo se reescribe cuando un jugador mejora su `mejor`. |
| `instance` | `Version` → `u32` | ~30 días, renovado en cada escritura persistente | Constantes del contrato; mantiene viva la instancia (y su código) mientras haya actividad. |

## Seguridad

- `jugador.require_auth()` es la primera línea de `lanzar`.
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
├── tipos.rs           # EstadoDia, Stats, EntradaTop, DataKey, Efecto, ResultadoTiro, TiroEvento
├── reglas.rs          # Lógica pura (sin Env), probada con tiros forzados
├── errores.rs         # Errores propios con #[contracterror]
├── almacenamiento.rs  # Lecturas/escrituras y TTL
└── test.rs            # Pruebas unitarias y de integración
```

## Desarrollo

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
stellar contract build
```
