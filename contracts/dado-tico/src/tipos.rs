//! Tipos de datos del contrato.
//!
//! Todas las estructuras son `contracttype` para poder guardarlas en el
//! almacenamiento de Soroban y devolverlas desde las funciones públicas.

use soroban_sdk::{contractevent, contracttype, Address, Vec};

/// Estado de un jugador en un día concreto.
///
/// Se guarda bajo la clave `DataKey::Dia(jugador, dia)`, por lo que el número
/// de día va siempre incluido en la clave: nunca dependemos de que expire una
/// entrada para reiniciar el día.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EstadoDia {
    /// Número de día (medianoche de Costa Rica).
    pub dia: u32,
    /// Tiros realizados hasta ahora (0..=5).
    pub intentos: u32,
    /// Puntaje acumulado del día; nunca baja de 0.
    pub puntaje_dia: i64,
    /// `true` cuando el día terminó: por el quinto tiro o por tres 6 seguidos.
    /// Cumple el papel de `terminado`; tras tres 6 `lanzar` devuelve `DiaTerminado`.
    pub cerrado: bool,
    /// Tiro que abrió la cadena de pares/impares y espera pareja.
    /// Se expone en `ver_estado` para que el frontend muestre la cadena en curso.
    pub cadena: Cadena,
    /// Seises consecutivos en este día (el 6 del jackpot también cuenta).
    pub seises_seguidos: u32,
    /// `true` si el tiro anterior fue un 1. Dura solo un tiro.
    pub zona_peligro: bool,
    /// Último tiro real desde la última escalerita (historial de escaleras).
    pub ultimo: Option<u32>,
    /// Penúltimo tiro real desde la última escalerita.
    pub penultimo: Option<u32>,
    /// Ofertas de bloqueo para el siguiente tiro (solo tras los intentos 1 a 4).
    /// Equivale a `Option<Ofertas>` (ver `OfertasDia`).
    pub ofertas: OfertasDia,
}

/// Equivalente a `Option<Ofertas>`: como con `Cadena`, `soroban-sdk` 30 no
/// genera la conversión XDR de pruebas de un `Option<struct propio>`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OfertasDia {
    /// Sin ofertas: intento 1, día terminado o ya usadas.
    Ninguna,
    /// Ofertas vigentes para el siguiente tiro de este mismo día.
    Disponibles(Ofertas),
}

impl OfertasDia {
    pub fn disponibles(&self) -> Option<&Ofertas> {
        match self {
            OfertasDia::Ninguna => None,
            OfertasDia::Disponibles(o) => Some(o),
        }
    }
}

/// Ofertas de bloqueo para el siguiente tiro. Los cuatro números son distintos.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ofertas {
    /// Oferta A: un número.
    pub a: u32,
    /// Oferta B: otro número.
    pub b: u32,
    /// Oferta C: un par; se puede bloquear uno de los dos o ambos.
    pub par: (u32, u32),
}

/// Equivalente a `Option<TiroPendiente>`.
///
/// `soroban-sdk` 30 no genera la conversión XDR (`testutils`) de un
/// `Option<struct propio>` dentro de un `#[contracttype]`, así que se usa un
/// enum con el mismo significado. El frontend lo recibe como unión etiquetada.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Cadena {
    /// No hay tiro pendiente: el siguiente empieza cadena.
    Vacia,
    /// Hay un tiro esperando pareja de la misma paridad.
    Pendiente(TiroPendiente),
}

impl Cadena {
    pub fn pendiente(&self) -> Option<&TiroPendiente> {
        match self {
            Cadena::Vacia => None,
            Cadena::Pendiente(t) => Some(t),
        }
    }
}

/// Tiro pendiente de una cadena de pares/impares.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TiroPendiente {
    /// Valor del tiro (1..=6).
    pub valor: u32,
    /// `true` si el valor es par.
    pub par: bool,
}

impl TiroPendiente {
    pub fn de(valor: u32) -> Self {
        Self {
            valor,
            par: valor.is_multiple_of(2),
        }
    }
}

impl EstadoDia {
    pub fn nuevo(dia: u32) -> Self {
        Self {
            dia,
            intentos: 0,
            puntaje_dia: 0,
            cerrado: false,
            cadena: Cadena::Vacia,
            seises_seguidos: 0,
            zona_peligro: false,
            ultimo: None,
            penultimo: None,
            ofertas: OfertasDia::Ninguna,
        }
    }
}

/// Estadísticas persistentes de un jugador.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    /// Racha acumulada (se reinicia si el jugador salta un día).
    pub acumulado: i64,
    /// Mejor acumulado histórico; ordena el top 10.
    pub mejor: i64,
    /// Último día cerrado (0 = ninguno).
    pub ultimo_dia: u32,
    /// Día con un estado sin cerrar (0 = ninguno). Permite el cierre perezoso.
    pub dia_activo: u32,
    /// Puntaje del día activo. Se guarda aquí (persistente) para que el cierre
    /// perezoso funcione aunque la entrada `temporary` del día ya haya expirado.
    pub puntaje_activo: i64,
}

/// Una entrada del ranking. Solo se guardan 10.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntradaTop {
    pub jugador: Address,
    pub mejor: i64,
}

/// Claves del almacenamiento del contrato.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// Estado temporal de un jugador en un día.
    Dia(Address, u32),
    /// Estadísticas persistentes de un jugador.
    Jugador(Address),
    /// Ranking persistente (máximo 10 entradas).
    Top,
    /// Versión del contrato, en almacenamiento de instancia.
    Version,
    /// Nombre visible del jugador (persistente).
    Nombre(Address),
}

/// Efecto aplicado por un tiro. `puntos` es el cambio pedido al puntaje
/// del día (puede ser negativo); el puntaje resultante nunca baja de 0.
/// Las variantes del `contracttype` usan campos posicionales.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Efecto {
    /// El tiro empieza cadena y suma su valor: `(valor, puntos)`.
    InicioCadena(u32, i64),
    /// Par de pares: suma `anterior × actual`: `(anterior, actual, puntos)`.
    ParPares(u32, u32, i64),
    /// Par de impares: resta `anterior × actual`: `(anterior, actual, puntos < 0)`.
    ParImpares(u32, u32, i64),
    /// Salió un 1: los puntos del día quedan en riesgo hasta el siguiente tiro
    /// (un 6 los salva). `(puntos_en_riesgo)`; en el quinto tiro se pierden ya.
    Uno(i64),
    /// Salió un 6 justo después de un 1: `(puntos_ganados)` (siempre `JACKPOT`).
    Jackpot(i64),
    /// Tres 6 seguidos: se pierde el día y la racha.
    /// `(puntaje_dia_perdido, racha_perdida)`. `mejor` no se toca.
    TresSeises(i64, i64),
    /// Escalerita ascendente `n, n+1, n+2`: suma `n·(n+1)·(n+2)` en lugar del
    /// valor del tiro. `(puntos)`.
    Escalerita(i64),
}

/// Resultado devuelto por `lanzar` y publicado como evento.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResultadoTiro {
    pub dia: u32,
    pub valor: u32,
    pub puntaje_dia: i64,
    pub intentos: u32,
    pub fin_dia: bool,
    pub efecto: Efecto,
    /// Caras bloqueadas en este tiro (vacío si no se bloqueó nada).
    pub bloqueados: Vec<u32>,
    /// Ofertas de bloqueo para el siguiente tiro (`Ninguna` si el día terminó).
    pub ofertas: OfertasDia,
}

/// Evento publicado en cada tiro. Tópicos: `("dado_tico", "tiro", jugador)`.
#[contractevent(topics = ["dado_tico", "tiro"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TiroEvento {
    #[topic]
    pub jugador: Address,
    pub dia: u32,
    pub valor: u32,
    pub puntaje_dia: i64,
    pub intentos: u32,
    pub fin_dia: bool,
    pub efecto: Efecto,
    pub bloqueados: Vec<u32>,
    pub ofertas: OfertasDia,
}
