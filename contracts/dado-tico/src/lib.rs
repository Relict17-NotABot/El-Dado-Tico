#![no_std]
pub mod almacenamiento;
pub mod bloqueos;
mod errores;
pub mod nombres;
pub mod reglas;
mod tipos;

pub use errores::ErrorDado;
pub use tipos::{
    Efecto, EntradaTop, EstadoDia, Ofertas, OfertasDia, ResultadoTiro, Stats, TiroEvento,
    TiroPendiente,
};

use bloqueos::Bloqueo;
use soroban_sdk::{contract, contractimpl, Address, Env, String, Vec};

#[contract]
pub struct DadoTicoContract;

#[contractimpl]
impl DadoTicoContract {
    /// Guarda la versión en almacenamiento de instancia y le asigna TTL.
    pub fn __constructor(env: Env) {
        almacenamiento::inicializar(&env);
    }

    /// Lanza el dado para `jugador`. Máximo 5 intentos por día de Costa Rica.
    ///
    /// `bloquear` es la elección de bloqueo para este tiro (vacía si no se
    /// bloquea nada); debe corresponder a las ofertas guardadas en el día.
    pub fn lanzar(
        env: Env,
        jugador: Address,
        bloquear: Vec<u32>,
    ) -> Result<ResultadoTiro, ErrorDado> {
        jugador.require_auth();

        let hoy = reglas::dia_de_timestamp(env.ledger().timestamp())?;
        // Cierre perezoso de un día anterior que quedó sin terminar.
        let previas = almacenamiento::leer_stats(&env, &jugador);
        let stats = reglas::cerrar_pendiente(&previas, hoy)?;
        let estado = almacenamiento::leer_estado(&env, &jugador, hoy)
            .unwrap_or_else(|| EstadoDia::nuevo(hoy));

        // Valida antes de consumir aleatoriedad: sin intentos no hay tiro.
        reglas::validar_intento(&estado)?;
        let bloqueo = Self::validar_bloqueo(&estado, &bloquear)?;
        let valor = Self::tirar_dado(&env, &bloqueo)?;
        let (mut nuevo, efecto) = reglas::aplicar_tiro(&estado, valor)?;
        // Tras los intentos 1 a 4, si el día sigue, ofertas para el siguiente tiro.
        if !nuevo.cerrado {
            nuevo.ofertas = OfertasDia::Disponibles(Self::sortear_ofertas(&env));
        }

        almacenamiento::guardar_estado(&env, &jugador, &nuevo);
        // Al quinto tiro se cierra el día (racha y mejor); si no, se guarda el parcial.
        // Con tres 6 el día se cierra aquí mismo con la racha en 0.
        let (stats, efecto) = reglas::registrar_progreso(&stats, &nuevo, efecto)?;
        almacenamiento::guardar_stats(&env, &jugador, &stats);
        almacenamiento::extender_nombre(&env, &jugador);
        // El top se reescribe cuando el jugador mejora su marca, o cuando cierra
        // un día y todavía no está en el top (así entra también con 0).
        let cerro_dia = stats.ultimo_dia != previas.ultimo_dia;
        if stats.mejor > previas.mejor
            || (cerro_dia && !almacenamiento::esta_en_top(&env, &jugador))
        {
            almacenamiento::registrar_top(&env, &jugador, stats.mejor);
        }
        let mut bloqueados = Vec::new(&env);
        for cara in bloqueo.caras() {
            bloqueados.push_back(*cara);
        }
        let salida = reglas::resultado(&nuevo, valor, efecto, bloqueados);
        TiroEvento {
            jugador,
            dia: salida.dia,
            valor: salida.valor,
            puntaje_dia: salida.puntaje_dia,
            intentos: salida.intentos,
            fin_dia: salida.fin_dia,
            efecto: salida.efecto.clone(),
            bloqueados: salida.bloqueados.clone(),
            ofertas: salida.ofertas.clone(),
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

    /// Pone (o cambia) el nombre visible del jugador. Requiere su firma.
    /// 1 a 24 bytes UTF-8, sin caracteres de control ni espacios en los bordes.
    pub fn poner_nombre(env: Env, jugador: Address, nombre: String) -> Result<(), ErrorDado> {
        jugador.require_auth();
        let largo = usize::try_from(nombre.len()).map_err(|_| ErrorDado::NombreInvalido)?;
        if largo > nombres::MAX_NOMBRE {
            return Err(ErrorDado::NombreInvalido);
        }
        let mut buffer = [0u8; nombres::MAX_NOMBRE];
        let bytes = buffer.get_mut(..largo).ok_or(ErrorDado::NombreInvalido)?;
        nombre.copy_into_slice(bytes);
        nombres::validar_nombre(bytes)?;
        almacenamiento::guardar_nombre(&env, &jugador, &nombre);
        Ok(())
    }

    /// Nombres de hasta 10 jugadores, en el mismo orden (texto vacío si no
    /// eligió nombre). Pensado para mostrar el top con nombres.
    pub fn ver_nombres(env: Env, jugadores: Vec<Address>) -> Vec<String> {
        let mut salida = Vec::new(&env);
        for jugador in jugadores.iter().take(almacenamiento::MAX_TOP as usize) {
            let nombre = almacenamiento::leer_nombre(&env, &jugador)
                .unwrap_or_else(|| String::from_str(&env, ""));
            salida.push_back(nombre);
        }
        salida
    }
}

impl DadoTicoContract {
    /// Convierte la elección (`Vec<u32>`) y la valida contra las ofertas del día.
    fn validar_bloqueo(estado: &EstadoDia, bloquear: &Vec<u32>) -> Result<Bloqueo, ErrorDado> {
        let ofertas = estado.ofertas.disponibles();
        if bloquear.is_empty() {
            return Ok(Bloqueo::ninguno());
        }
        if ofertas.is_none() {
            return Err(ErrorDado::BloqueoNoDisponible);
        }
        if bloquear.len() > 2 {
            return Err(ErrorDado::BloqueoInvalido);
        }
        let mut buffer = [0u32; 2];
        for (hueco, valor) in buffer.iter_mut().zip(bloquear.iter()) {
            *hueco = valor;
        }
        let n = usize::try_from(bloquear.len()).map_err(|_| ErrorDado::BloqueoInvalido)?;
        let eleccion = buffer.get(..n).ok_or(ErrorDado::BloqueoInvalido)?;
        bloqueos::validar_eleccion(ofertas, eleccion)
    }

    /// Ofertas de bloqueo con el PRNG del entorno.
    fn sortear_ofertas(env: &Env) -> Ofertas {
        let mut sorteo = |n: u32| -> u32 {
            let r: u64 = env.prng().gen_range(0..u64::from(n.max(1)));
            u32::try_from(r).unwrap_or(0)
        };
        bloqueos::generar_ofertas(&mut sorteo)
    }

    /// Tiro con el PRNG del entorno entre las caras no bloqueadas
    /// (no apto para dinero real: ver README).
    fn tirar_dado(env: &Env, bloqueo: &Bloqueo) -> Result<u32, ErrorDado> {
        let caras = bloqueos::caras_permitidas(bloqueo).len();
        let idx: u64 = env.prng().gen_range(0..u64::from(caras));
        let idx = u32::try_from(idx).map_err(|_| ErrorDado::TiroFueraDeRango)?;
        bloqueos::tiro_desde_indice(bloqueo, idx)
    }
}

mod test;
