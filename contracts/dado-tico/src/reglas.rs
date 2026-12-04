//! Lógica pura del juego: no usa `Env`, por lo que se prueba con tiros forzados.
//!
//! Fase 2: cadenas de pares e impares (regla 5). Las reglas del 1, el
//! jackpot, los tres 6, la escalerita y los bloqueos se agregarán en fases
//! siguientes, por prioridad, encima de `efecto_cadena`.

use crate::errores::ErrorDado;
use crate::tipos::{Cadena, Efecto, EstadoDia, ResultadoTiro, Stats, TiroPendiente};

/// Intentos por jugador y día.
pub const INTENTOS_POR_DIA: u32 = 5;
/// Puntos del jackpot (un 6 justo después de un 1).
pub const JACKPOT: i64 = 50;
/// Un día tiene 86.400 segundos; ~17.280 ledgers (5 s/ledger).
pub const SEGUNDOS_POR_DIA: u64 = 86_400;
/// Costa Rica es UTC-6: restamos 6 h para que el día cambie a medianoche local.
pub const AJUSTE_COSTA_RICA: u64 = 6 * 3_600;

/// Día local de Costa Rica derivado del timestamp del ledger.
pub fn dia_de_timestamp(timestamp: u64) -> Result<u32, ErrorDado> {
    let ajustado = timestamp.saturating_sub(AJUSTE_COSTA_RICA);
    let dias = ajustado / SEGUNDOS_POR_DIA;
    u32::try_from(dias).map_err(|_| ErrorDado::DiaFueraDeRango)
}

/// Comprueba que el jugador todavía puede tirar hoy.
pub fn validar_intento(estado: &EstadoDia) -> Result<(), ErrorDado> {
    // Primero el límite de intentos: el sexto tiro siempre es `SinIntentos`.
    // `DiaTerminado` queda para días cerrados antes de tiempo (tres 6).
    if estado.intentos >= INTENTOS_POR_DIA {
        return Err(ErrorDado::SinIntentos);
    }
    if estado.cerrado {
        return Err(ErrorDado::DiaTerminado);
    }
    Ok(())
}

/// Aplica un tiro `1..=6` a un estado y devuelve el estado nuevo y su efecto.
///
/// Funciones puras: no leen ni escriben almacenamiento. El llamador es
/// responsable de obtener el valor con `env.prng()` y de persistir el resultado.
pub fn aplicar_tiro(estado: &EstadoDia, valor: u32) -> Result<(EstadoDia, Efecto), ErrorDado> {
    if !(1..=6).contains(&valor) {
        return Err(ErrorDado::TiroFueraDeRango);
    }
    validar_intento(estado)?;

    let (efecto, puntos, cadena) = efecto_cadena(&estado.cadena, valor)?;
    let puntaje_dia = estado
        .puntaje_dia
        .checked_add(puntos)
        .ok_or(ErrorDado::Desbordamiento)?
        .max(0);
    let intentos = estado
        .intentos
        .checked_add(1)
        .ok_or(ErrorDado::Desbordamiento)?;

    let nuevo = EstadoDia {
        dia: estado.dia,
        intentos,
        puntaje_dia,
        // El quinto tiro cierra el día.
        cerrado: intentos == INTENTOS_POR_DIA,
        cadena,
        seises_seguidos: estado.seises_seguidos,
        zona_peligro: estado.zona_peligro,
    };
    Ok((nuevo, efecto))
}

/// Regla 5 (pares/impares). Devuelve el efecto, el cambio de puntaje y la
/// cadena que queda.
///
/// - Sin pendiente: el tiro suma su valor y queda pendiente.
/// - Misma paridad que el pendiente: se completa el par (pares suman,
///   impares restan `anterior × actual`) y la cadena se vacía. El valor del
///   tiro que completa el par no se suma aparte.
/// - Paridad distinta: el tiro empieza cadena nueva, suma su valor y queda pendiente.
///
/// El producto es solo contra el tiro anterior, nunca acumulado.
pub fn efecto_cadena(cadena: &Cadena, valor: u32) -> Result<(Efecto, i64, Cadena), ErrorDado> {
    let actual = TiroPendiente::de(valor);
    match cadena.pendiente() {
        Some(anterior) if anterior.par == actual.par => {
            let producto = i64::from(anterior.valor)
                .checked_mul(i64::from(valor))
                .ok_or(ErrorDado::Desbordamiento)?;
            if actual.par {
                Ok((
                    Efecto::ParPares(anterior.valor, valor, producto),
                    producto,
                    Cadena::Vacia,
                ))
            } else {
                let resta = producto.checked_neg().ok_or(ErrorDado::Desbordamiento)?;
                Ok((
                    Efecto::ParImpares(anterior.valor, valor, resta),
                    resta,
                    Cadena::Vacia,
                ))
            }
        }
        // Sin pendiente o con paridad distinta: empieza cadena nueva.
        _ => {
            let puntos = i64::from(valor);
            Ok((
                Efecto::InicioCadena(valor, puntos),
                puntos,
                Cadena::Pendiente(actual),
            ))
        }
    }
}

/// Resultado público (y cuerpo del evento) de un tiro ya aplicado.
pub fn resultado(estado: &EstadoDia, valor: u32, efecto: Efecto) -> ResultadoTiro {
    ResultadoTiro {
        dia: estado.dia,
        valor,
        puntaje_dia: estado.puntaje_dia,
        intentos: estado.intentos,
        fin_dia: estado.cerrado,
        efecto,
    }
}

/// Cierra un día: suma la racha si fue consecutivo, si no la reinicia;
/// actualiza el mejor y limpia el día activo.
pub fn cerrar_dia(stats: &Stats, puntaje_dia: i64, dia: u32) -> Result<Stats, ErrorDado> {
    let puntaje = puntaje_dia.max(0);
    let consecutivo = stats.ultimo_dia != 0
        && dia
            == stats
                .ultimo_dia
                .checked_add(1)
                .ok_or(ErrorDado::DiaFueraDeRango)?;

    let acumulado = if consecutivo {
        stats.acumulado.saturating_add(puntaje)
    } else {
        puntaje
    };

    Ok(Stats {
        acumulado,
        mejor: stats.mejor.max(acumulado),
        ultimo_dia: dia,
        dia_activo: 0,
        puntaje_activo: 0,
    })
}

/// Cierre perezoso: si quedó un día anterior a `hoy` sin terminar, se cierra
/// con el puntaje que tenía. Si no hay nada pendiente, devuelve las mismas stats.
pub fn cerrar_pendiente(stats: &Stats, hoy: u32) -> Result<Stats, ErrorDado> {
    if stats.dia_activo != 0 && stats.dia_activo < hoy {
        cerrar_dia(stats, stats.puntaje_activo, stats.dia_activo)
    } else {
        Ok(stats.clone())
    }
}

/// Refleja en las stats un tiro ya aplicado: cierra el día si terminó o
/// lo deja marcado como activo con su puntaje parcial.
pub fn registrar_progreso(stats: &Stats, estado: &EstadoDia) -> Result<Stats, ErrorDado> {
    if estado.cerrado {
        cerrar_dia(stats, estado.puntaje_dia, estado.dia)
    } else {
        Ok(Stats {
            dia_activo: estado.dia,
            puntaje_activo: estado.puntaje_dia,
            ..stats.clone()
        })
    }
}
