#![no_std]
pub mod almacenamiento;
mod errores;
pub mod reglas;
mod tipos;

pub use errores::ErrorDado;
pub use tipos::{Efecto, EntradaTop, EstadoDia, ResultadoTiro, Stats};

use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct DadoTicoContract;

#[contractimpl]
impl DadoTicoContract {
    /// Guarda la versión en almacenamiento de instancia y le asigna TTL.
    pub fn __constructor(env: Env) {
        almacenamiento::inicializar(&env);
    }

    /// Lanza el dado para `jugador`. Máximo 5 intentos por día de Costa Rica.
    pub fn lanzar(env: Env, jugador: Address) -> Result<ResultadoTiro, ErrorDado> {
        jugador.require_auth();

        let hoy = reglas::dia_de_timestamp(env.ledger().timestamp())?;
        // Cierre perezoso de un día anterior que quedó sin terminar.
        let previas = almacenamiento::leer_stats(&env, &jugador);
        let stats = reglas::cerrar_pendiente(&previas, hoy)?;
        let estado = almacenamiento::leer_estado(&env, &jugador, hoy)
            .unwrap_or_else(|| EstadoDia::nuevo(hoy));

        // Valida antes de consumir aleatoriedad: sin intentos no hay tiro.
        reglas::validar_intento(&estado)?;
        let valor = Self::tirar_dado(&env)?;
        let (nuevo, efecto) = reglas::aplicar_tiro(&estado, valor)?;

        almacenamiento::guardar_estado(&env, &jugador, &nuevo);
        // Al quinto tiro se cierra el día (racha y mejor); si no, se guarda el parcial.
        let stats = reglas::registrar_progreso(&stats, &nuevo)?;
        almacenamiento::guardar_stats(&env, &jugador, &stats);
        // El top solo se reescribe cuando el jugador mejora su marca.
        if stats.mejor > previas.mejor {
            almacenamiento::registrar_top(&env, &jugador, stats.mejor);
        }
        Ok(reglas::resultado(&nuevo, valor, efecto))
    }
}

impl DadoTicoContract {
    /// Tiro 1..=6 con el PRNG del entorno (no apto para dinero real: ver README).
    fn tirar_dado(env: &Env) -> Result<u32, ErrorDado> {
        let valor: u64 = env.prng().gen_range(1..=6);
        u32::try_from(valor).map_err(|_| ErrorDado::TiroFueraDeRango)
    }
}

mod test;
