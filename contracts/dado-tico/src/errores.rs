//! Errores propios del contrato (`#[contracterror]`).
//!
//! Se usan en lugar de `unwrap`, `expect`, `panic!` o `assert!` dentro del
//! código del contrato.

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ErrorDado {
    /// El jugador ya usó sus 5 intentos del día.
    SinIntentos = 1,
    /// El día ya fue cerrado (por 5 tiros o por tres 6 en fases futuras).
    DiaTerminado = 2,
    /// El valor del dado está fuera de 1..=6.
    TiroFueraDeRango = 3,
    /// El día calculado no cabe en u32.
    DiaFueraDeRango = 4,
    /// La suma/puntaje desbordó i64.
    Desbordamiento = 5,
    /// Estado interno inconsistente (por ejemplo, un día cerrado mal marcado).
    EstadoInvalido = 6,
}
