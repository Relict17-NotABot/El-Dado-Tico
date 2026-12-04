//! Lógica pura del juego: no usa `Env`, por lo que se prueba con tiros forzados.
//!
//! Prioridad por tiro (solo aplica la primera que corresponda):
//! 1. Tres 6 seguidos. 2. Sale 1. 3. Jackpot (6 tras un 1).
//! 4. Escalerita ascendente. 5. Pares/impares.

use crate::errores::ErrorDado;
use crate::tipos::{Cadena, Efecto, EstadoDia, OfertasDia, ResultadoTiro, Stats, TiroPendiente};
use soroban_sdk::Vec;

/// Intentos por jugador y día.
pub const INTENTOS_POR_DIA: u32 = 5;
/// Puntos del jackpot (un 6 justo después de un 1).
pub const JACKPOT: i64 = 50;
/// Seises seguidos que hacen perder el día.
pub const SEISES_PARA_PERDER: u32 = 3;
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
    // Un día perdido por tres 6 siempre responde `DiaTerminado`, aunque haya
    // ocurrido en el quinto tiro.
    if estado.cerrado && estado.seises_seguidos >= SEISES_PARA_PERDER {
        return Err(ErrorDado::DiaTerminado);
    }
    // Si no, el sexto tiro es `SinIntentos`.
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
///
/// Pipeline: primero un paso común y luego las reglas por prioridad; solo
/// aplica la primera que corresponda.
pub fn aplicar_tiro(estado: &EstadoDia, valor: u32) -> Result<(EstadoDia, Efecto), ErrorDado> {
    if !(1..=6).contains(&valor) {
        return Err(ErrorDado::TiroFueraDeRango);
    }
    validar_intento(estado)?;

    let base = paso_comun(estado, valor)?;
    let (nuevo, efecto) = aplicar_reglas(estado, &base, valor)?;
    Ok((actualizar_historial(nuevo, valor, &efecto), efecto))
}

/// Reglas por prioridad sobre el estado ya pasado por el paso común.
/// `previo` es el estado antes del tiro (para la zona de peligro).
fn aplicar_reglas(
    previo: &EstadoDia,
    base: &EstadoDia,
    valor: u32,
) -> Result<(EstadoDia, Efecto), ErrorDado> {
    // Puntos en riesgo: si el tiro anterior fue un 1 y este no es un 6, se
    // pierden antes de evaluar el tiro (que luego sigue las reglas normales).
    let sin_riesgo;
    let base = if previo.zona_peligro && valor != 6 {
        sin_riesgo = EstadoDia {
            puntaje_dia: 0,
            ..base.clone()
        };
        &sin_riesgo
    } else {
        base
    };
    // 1. Tres 6 seguidos.
    if base.seises_seguidos >= SEISES_PARA_PERDER {
        return Ok(regla_tres_seises(base));
    }
    // 2. Sale 1.
    if valor == 1 {
        return Ok(regla_uno(base));
    }
    // 3. Jackpot: 6 justo después de un 1 (zona de peligro del estado previo).
    if valor == 6 && previo.zona_peligro {
        return regla_jackpot(base);
    }
    // 4. Escalerita ascendente con los dos tiros previos del historial.
    if let Some(efecto) = regla_escalerita(previo.penultimo, previo.ultimo, valor)? {
        return aplicar_escalerita(base, efecto);
    }
    // 5. Pares/impares.
    regla_cadena(base, valor)
}

/// Historial de escaleras al final de cada tiro: si hubo escalerita se vacía;
/// si no, se desplaza (`penultimo = ultimo; ultimo = tiro`). Aplica a todos
/// los tiros, incluidos los resueltos por el 1 y el jackpot.
fn actualizar_historial(estado: EstadoDia, valor: u32, efecto: &Efecto) -> EstadoDia {
    if matches!(efecto, Efecto::Escalerita(_)) {
        EstadoDia {
            ultimo: None,
            penultimo: None,
            ..estado
        }
    } else {
        EstadoDia {
            penultimo: estado.ultimo,
            ultimo: Some(valor),
            ..estado
        }
    }
}

/// Paso común antes de las reglas: consume un intento, actualiza el contador
/// de seises (+1 con un 6, 0 con cualquier otro) y consume la zona de peligro.
/// El puntaje y la cadena quedan como venían; cada regla los ajusta.
pub fn paso_comun(estado: &EstadoDia, valor: u32) -> Result<EstadoDia, ErrorDado> {
    let intentos = estado
        .intentos
        .checked_add(1)
        .ok_or(ErrorDado::Desbordamiento)?;
    let seises_seguidos = if valor == 6 {
        estado
            .seises_seguidos
            .checked_add(1)
            .ok_or(ErrorDado::Desbordamiento)?
    } else {
        0
    };
    Ok(EstadoDia {
        intentos,
        seises_seguidos,
        // Dura solo un tiro: solo la regla del 1 puede volver a activarla.
        zona_peligro: false,
        // Las ofertas se usan (o se descartan) en este tiro: no se reutilizan.
        ofertas: OfertasDia::Ninguna,
        // El quinto tiro cierra el día.
        cerrado: intentos == INTENTOS_POR_DIA,
        ..estado.clone()
    })
}

/// Suma `puntos` (puede ser negativo) al puntaje del día con piso 0.
fn sumar_puntaje(puntaje: i64, puntos: i64) -> Result<i64, ErrorDado> {
    Ok(puntaje
        .checked_add(puntos)
        .ok_or(ErrorDado::Desbordamiento)?
        .max(0))
}

/// Regla 1: tres 6 seguidos. El puntaje del día pasa a 0 y el día termina
/// de inmediato (se pierden los intentos restantes). La racha perdida la
/// completa `registrar_progreso`, que conoce las stats.
fn regla_tres_seises(base: &EstadoDia) -> (EstadoDia, Efecto) {
    let nuevo = EstadoDia {
        puntaje_dia: 0,
        cadena: Cadena::Vacia,
        cerrado: true,
        ..base.clone()
    };
    (nuevo, Efecto::TresSeises(base.puntaje_dia, 0))
}

/// Regla 2: sale 1. Los puntos del día quedan EN RIESGO (no se tocan todavía):
/// si el siguiente tiro es 6 hay jackpot y se conservan; si no, se pierden.
/// Si el 1 es el último tiro del día no hay forma de salvarlos: se pierden ya.
/// `Efecto::Uno(puntos)` informa los puntos en riesgo (o perdidos al cierre).
fn regla_uno(base: &EstadoDia) -> (EstadoDia, Efecto) {
    let nuevo = EstadoDia {
        puntaje_dia: if base.cerrado { 0 } else { base.puntaje_dia },
        cadena: Cadena::Vacia,
        zona_peligro: !base.cerrado,
        ..base.clone()
    };
    (nuevo, Efecto::Uno(base.puntaje_dia))
}

/// Regla 4: escalerita ascendente. Si `penultimo`, `ultimo` y `valor` son
/// `n, n+1, n+2`, devuelve `Efecto::Escalerita(n·(n+1)·(n+2))`.
/// Descendentes (6,5,4) o con saltos (2,4,6) no cuentan.
pub fn regla_escalerita(
    penultimo: Option<u32>,
    ultimo: Option<u32>,
    valor: u32,
) -> Result<Option<Efecto>, ErrorDado> {
    let (Some(n), Some(m)) = (penultimo, ultimo) else {
        return Ok(None);
    };
    if n.checked_add(1) != Some(m) || m.checked_add(1) != Some(valor) {
        return Ok(None);
    }
    let producto = i64::from(n)
        .checked_mul(i64::from(m))
        .and_then(|p| p.checked_mul(i64::from(valor)))
        .ok_or(ErrorDado::Desbordamiento)?;
    Ok(Some(Efecto::Escalerita(producto)))
}

/// Aplica una escalerita: suma el producto en lugar del valor del tiro y
/// limpia la cadena (el tiro no empieza cadena nueva). El historial lo
/// limpia `actualizar_historial`; el contador de seises no se toca.
fn aplicar_escalerita(base: &EstadoDia, efecto: Efecto) -> Result<(EstadoDia, Efecto), ErrorDado> {
    let Efecto::Escalerita(puntos) = efecto else {
        return Err(ErrorDado::EstadoInvalido);
    };
    let nuevo = EstadoDia {
        puntaje_dia: sumar_puntaje(base.puntaje_dia, puntos)?,
        cadena: Cadena::Vacia,
        ..base.clone()
    };
    Ok((nuevo, efecto))
}

/// Regla 3: jackpot. Suma `JACKPOT` y el 6 no empieza cadena.
fn regla_jackpot(base: &EstadoDia) -> Result<(EstadoDia, Efecto), ErrorDado> {
    let nuevo = EstadoDia {
        puntaje_dia: sumar_puntaje(base.puntaje_dia, JACKPOT)?,
        cadena: Cadena::Vacia,
        ..base.clone()
    };
    Ok((nuevo, Efecto::Jackpot(JACKPOT)))
}

/// Regla 5 aplicada sobre el estado ya pasado por el paso común.
fn regla_cadena(base: &EstadoDia, valor: u32) -> Result<(EstadoDia, Efecto), ErrorDado> {
    let (efecto, puntos, cadena) = efecto_cadena(&base.cadena, valor)?;
    let nuevo = EstadoDia {
        puntaje_dia: sumar_puntaje(base.puntaje_dia, puntos)?,
        cadena,
        ..base.clone()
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
/// `bloqueados` llega construido desde `lib.rs` (un `Vec` necesita `Env`).
pub fn resultado(
    estado: &EstadoDia,
    valor: u32,
    efecto: Efecto,
    bloqueados: Vec<u32>,
) -> ResultadoTiro {
    ResultadoTiro {
        dia: estado.dia,
        valor,
        puntaje_dia: estado.puntaje_dia,
        intentos: estado.intentos,
        fin_dia: estado.cerrado,
        efecto,
        bloqueados,
        ofertas: estado.ofertas.clone(),
    }
}

/// `true` si `dia` es el siguiente al último día cerrado.
fn es_consecutivo(stats: &Stats, dia: u32) -> Result<bool, ErrorDado> {
    Ok(stats.ultimo_dia != 0
        && dia
            == stats
                .ultimo_dia
                .checked_add(1)
                .ok_or(ErrorDado::DiaFueraDeRango)?)
}

/// `true` si `dia` ya fue cerrado: el cierre es idempotente.
fn ya_cerrado(stats: &Stats, dia: u32) -> bool {
    stats.ultimo_dia != 0 && dia <= stats.ultimo_dia
}

/// Cierra un día: suma la racha si fue consecutivo, si no la reinicia;
/// actualiza el mejor y limpia el día activo. Un día ya cerrado no se
/// vuelve a contar.
pub fn cerrar_dia(stats: &Stats, puntaje_dia: i64, dia: u32) -> Result<Stats, ErrorDado> {
    if ya_cerrado(stats, dia) {
        return Ok(stats.clone());
    }
    let puntaje = puntaje_dia.max(0);
    let acumulado = if es_consecutivo(stats, dia)? {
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

/// Cierre por tres 6: la racha queda en 0 y `mejor` no se toca. El día
/// cuenta como jugado (`ultimo_dia = dia`), así que mañana sigue la racha
/// desde 0. Devuelve también la racha perdida.
pub fn cerrar_dia_perdido(stats: &Stats, dia: u32) -> Result<(Stats, i64), ErrorDado> {
    if ya_cerrado(stats, dia) {
        return Ok((stats.clone(), 0));
    }
    let racha_perdida = if es_consecutivo(stats, dia)? {
        stats.acumulado
    } else {
        0
    };
    let cerradas = Stats {
        acumulado: 0,
        mejor: stats.mejor,
        ultimo_dia: dia,
        dia_activo: 0,
        puntaje_activo: 0,
    };
    Ok((cerradas, racha_perdida))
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

/// Refleja en las stats un tiro ya aplicado: cierra el día si terminó (con
/// racha perdida si fue por tres 6) o lo deja activo con su puntaje parcial.
/// Devuelve el efecto completo (`TresSeises` lleva la racha perdida).
pub fn registrar_progreso(
    stats: &Stats,
    estado: &EstadoDia,
    efecto: Efecto,
) -> Result<(Stats, Efecto), ErrorDado> {
    if let Efecto::TresSeises(puntaje_perdido, _) = efecto {
        let (cerradas, racha_perdida) = cerrar_dia_perdido(stats, estado.dia)?;
        return Ok((cerradas, Efecto::TresSeises(puntaje_perdido, racha_perdida)));
    }
    if estado.cerrado {
        return Ok((cerrar_dia(stats, estado.puntaje_dia, estado.dia)?, efecto));
    }
    let activas = Stats {
        dia_activo: estado.dia,
        // Con puntos en riesgo (zona de peligro) el día solo tiene asegurado 0:
        // si el jugador no vuelve a tirar, el cierre perezoso los da por perdidos.
        puntaje_activo: if estado.zona_peligro {
            0
        } else {
            estado.puntaje_dia
        },
        ..stats.clone()
    };
    Ok((activas, efecto))
}
