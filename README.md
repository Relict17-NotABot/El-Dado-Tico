# El Dado Tico — Pura Vida Arcade

Contrato Soroban (Rust) para el minijuego **El Dado Tico** en Stellar Testnet.

Estado actual: **Fase 1** (tiro simple, límite de intentos, cierre de día, racha, mejor y top 10).

## Estructura

```
contracts/dado-tico/src/
├── lib.rs             # Funciones públicas del contrato
├── tipos.rs           # EstadoDia, Stats, EntradaTop, DataKey, Efecto
├── reglas.rs          # Lógica pura (sin Env), fácil de probar con tiros forzados
├── errores.rs         # Errores propios con #[contracterror]
├── almacenamiento.rs  # Lecturas/escrituras y TTL
└── test.rs            # Pruebas unitarias
```

## Desarrollo

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

La documentación detallada de reglas y estrategia de TTL se agregará al final de la Fase 1.
