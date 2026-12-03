//! Lógica pura del juego: no usa `Env`, por lo que se prueba con tiros forzados.
//!
//! En la Fase 1 cada tiro suma su valor al puntaje del día. Las reglas de
//! pares/impares, el 1, el jackpot, los tres 6, la escalerita y los bloqueos
//! se agregarán en fases siguientes cambiando solo `aplicar_tiro`.

use crate::errores::ErrorDado;
use crate::tipos::{Efecto, EstadoDia, ResultadoTiro, Stats};

/// Intentos por jugador y día.
pub const INTENTOS_POR_DIA: u32 = 5;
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

    let puntos = i64::from(valor);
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
        cadena: estado.cadena.clone(),
    };
    Ok((nuevo, Efecto::PuntajeSimple(valor, puntos)))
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
