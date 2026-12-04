#![no_std]
pub mod almacenamiento;
pub mod bloqueos;
mod errores;
pub mod reglas;
mod tipos;

pub use errores::ErrorDado;
pub use tipos::{
    Efecto, EntradaTop, EstadoDia, Ofertas, OfertasDia, ResultadoTiro, Stats, TiroEvento,
    TiroPendiente,
};

use soroban_sdk::{contract, contractimpl, Address, Env, Vec};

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
        // Con tres 6 el día se cierra aquí mismo con la racha en 0.
        let (stats, efecto) = reglas::registrar_progreso(&stats, &nuevo, efecto)?;
        almacenamiento::guardar_stats(&env, &jugador, &stats);
        // El top solo se reescribe cuando el jugador mejora su marca.
        if stats.mejor > previas.mejor {
            almacenamiento::registrar_top(&env, &jugador, stats.mejor);
        }
        let salida = reglas::resultado(&nuevo, valor, efecto);
        TiroEvento {
            jugador,
            dia: salida.dia,
            valor: salida.valor,
            puntaje_dia: salida.puntaje_dia,
            intentos: salida.intentos,
            fin_dia: salida.fin_dia,
            efecto: salida.efecto.clone(),
        }
        .publish(&env);
        Ok(salida)
    }

    /// Estado del día actual del jugador (vacío si todavía no ha tirado hoy).
    pub fn ver_estado(env: Env, jugador: Address) -> Result<EstadoDia, ErrorDado> {
        let hoy = reglas::dia_de_timestamp(env.ledger().timestamp())?;
        Ok(almacenamiento::leer_estado(&env, &jugador, hoy)
            .unwrap_or_else(|| EstadoDia::nuevo(hoy)))
    }

    /// Estadísticas del jugador. Si tiene un día anterior sin terminar, se
    /// muestra ya cerrado (sin escribir: el cierre real ocurre en `lanzar`).
    pub fn ver_jugador(env: Env, jugador: Address) -> Result<Stats, ErrorDado> {
        let hoy = reglas::dia_de_timestamp(env.ledger().timestamp())?;
        reglas::cerrar_pendiente(&almacenamiento::leer_stats(&env, &jugador), hoy)
    }

    /// Top 10 ordenado de mayor a menor `mejor`.
    pub fn ver_top(env: Env) -> Vec<EntradaTop> {
        almacenamiento::leer_top(&env)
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
