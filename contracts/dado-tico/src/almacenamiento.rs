//! Lecturas, escrituras y TTL del contrato.
//!
//! - `temporary`: estado del día. La clave incluye el jugador **y** el número
//!   de día, así que el reinicio diario nunca depende de la expiración.
//! - `persistent`: estadísticas del jugador y el top 10 (máximo 10 entradas).
//! - `instance`: versión del contrato y constantes pequeñas.

use soroban_sdk::{Address, Env, String, Vec};

use crate::tipos::{DataKey, EntradaTop, EstadoDia, Stats};

/// Ledgers por día (5 s/ledger → 86.400/5).
pub const LEDGERS_POR_DIA: u32 = 17_280;
/// El estado del día se extiende a ~2 días para que no expire a mitad de día.
pub const TTL_ESTADO_DIA: u32 = LEDGERS_POR_DIA * 2;
/// Los datos persistentes se extienden a ~30 días en cada escritura.
pub const TTL_PERSISTENTE: u32 = LEDGERS_POR_DIA * 30;
/// La instancia también se extiende en cada escritura.
pub const TTL_INSTANCIA: u32 = LEDGERS_POR_DIA * 30;
/// Versión guardada en la instancia.
pub const VERSION_CONTRATO: u32 = 1;
/// Tamaño máximo del ranking.
pub const MAX_TOP: u32 = 10;

/// Nunca pedir más del máximo permitido por la red (`Storage::max_ttl`).
fn tope(env: &Env, deseado: u32) -> u32 {
    core::cmp::min(deseado, env.storage().max_ttl())
}

/// Inicializa la instancia con su versión y le da TTL.
pub fn inicializar(env: &Env) {
    env.storage()
        .instance()
        .set(&DataKey::Version, &VERSION_CONTRATO);
    extender_instancia(env);
}

/// Extiende el TTL de la instancia en cada escritura persistente.
pub fn extender_instancia(env: &Env) {
    let ttl = tope(env, TTL_INSTANCIA);
    env.storage().instance().extend_ttl(ttl / 2, ttl);
}

/// Lee el estado de un jugador en un día concreto.
pub fn leer_estado(env: &Env, jugador: &Address, dia: u32) -> Option<EstadoDia> {
    env.storage()
        .temporary()
        .get(&DataKey::Dia(jugador.clone(), dia))
}

/// Guarda el estado del día y renueva su TTL (~2 días).
pub fn guardar_estado(env: &Env, jugador: &Address, estado: &EstadoDia) {
    let clave = DataKey::Dia(jugador.clone(), estado.dia);
    env.storage().temporary().set(&clave, estado);
    let ttl = tope(env, TTL_ESTADO_DIA);
    env.storage().temporary().extend_ttl(&clave, ttl / 2, ttl);
}

/// Lee las estadísticas persistentes de un jugador (o valores iniciales).
pub fn leer_stats(env: &Env, jugador: &Address) -> Stats {
    env.storage()
        .persistent()
        .get(&DataKey::Jugador(jugador.clone()))
        .unwrap_or_default()
}

/// Guarda estadísticas y renueva su TTL.
pub fn guardar_stats(env: &Env, jugador: &Address, stats: &Stats) {
    let clave = DataKey::Jugador(jugador.clone());
    env.storage().persistent().set(&clave, stats);
    let ttl = tope(env, TTL_PERSISTENTE);
    env.storage().persistent().extend_ttl(&clave, ttl / 2, ttl);
    extender_instancia(env);
}

/// Devuelve el top 10 ordenado de mayor a menor `mejor`.
pub fn leer_top(env: &Env) -> Vec<EntradaTop> {
    env.storage()
        .persistent()
        .get(&DataKey::Top)
        .unwrap_or_else(|| Vec::new(env))
}

/// Guarda el top (siempre ≤ 10 entradas) y renueva su TTL.
pub fn guardar_top(env: &Env, top: &Vec<EntradaTop>) {
    env.storage().persistent().set(&DataKey::Top, top);
    let ttl = tope(env, TTL_PERSISTENTE);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Top, ttl / 2, ttl);
    extender_instancia(env);
}

/// Inserta/actualiza a un jugador en el top ordenado y recorta a 10.
///
/// Si el jugador ya estaba, se reemplaza su entrada anterior: nunca hay
/// más de una entrada por dirección ni estructuras sin límite.
/// `true` si el jugador ya tiene una entrada en el top.
pub fn esta_en_top(env: &Env, jugador: &Address) -> bool {
    leer_top(env).iter().any(|e| e.jugador == *jugador)
}

pub fn registrar_top(env: &Env, jugador: &Address, mejor: i64) {
    let actual = leer_top(env);
    let mut sin_jugador = Vec::new(env);
    for entrada in actual.iter() {
        if entrada.jugador != *jugador {
            sin_jugador.push_back(entrada);
        }
    }

    let nueva = EntradaTop {
        jugador: jugador.clone(),
        mejor,
    };
    let mut resultado = Vec::new(env);
    let mut insertado = false;
    for entrada in sin_jugador.iter() {
        if !insertado && nueva.mejor > entrada.mejor {
            resultado.push_back(nueva.clone());
            insertado = true;
        }
        resultado.push_back(entrada);
    }
    if !insertado {
        resultado.push_back(nueva);
    }
    while resultado.len() > MAX_TOP {
        resultado.pop_back();
    }
    guardar_top(env, &resultado);
}

/// Nombre visible del jugador, si eligió uno.
pub fn leer_nombre(env: &Env, jugador: &Address) -> Option<String> {
    env.storage()
        .persistent()
        .get(&DataKey::Nombre(jugador.clone()))
}

/// Guarda el nombre (ya validado) y renueva su TTL.
pub fn guardar_nombre(env: &Env, jugador: &Address, nombre: &String) {
    let clave = DataKey::Nombre(jugador.clone());
    env.storage().persistent().set(&clave, nombre);
    let ttl = tope(env, TTL_PERSISTENTE);
    env.storage().persistent().extend_ttl(&clave, ttl / 2, ttl);
    extender_instancia(env);
}

/// Renueva el TTL del nombre si existe (se llama en cada tiro).
pub fn extender_nombre(env: &Env, jugador: &Address) {
    let clave = DataKey::Nombre(jugador.clone());
    if env.storage().persistent().has(&clave) {
        let ttl = tope(env, TTL_PERSISTENTE);
        env.storage().persistent().extend_ttl(&clave, ttl / 2, ttl);
    }
}
