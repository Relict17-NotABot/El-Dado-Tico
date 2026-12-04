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
    /// El día terminó antes de tiempo por tres 6 seguidos.
    DiaTerminado = 2,
    /// El valor del dado está fuera de 1..=6.
    TiroFueraDeRango = 3,
    /// El día calculado no cabe en u32.
    DiaFueraDeRango = 4,
    /// La suma/puntaje desbordó i64.
    Desbordamiento = 5,
    /// Estado interno inconsistente (por ejemplo, un día cerrado mal marcado).
    EstadoInvalido = 6,
    /// Se pidió bloquear sin ofertas vigentes (intento 1, día nuevo o terminado).
    BloqueoNoDisponible = 7,
    /// La elección de bloqueo no corresponde a las ofertas (combina ofertas,
    /// números no ofrecidos, duplicados, más de 2 o fuera de 1..=6).
    BloqueoInvalido = 8,
    /// El nombre no es válido: vacío, de más de 24 bytes, con caracteres de
    /// control, con espacios al inicio o al final, o que no es UTF-8.
    NombreInvalido = 9,
}
