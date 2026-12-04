//! Bloqueos (Fase 5): lógica pura, sin `Env`.
//!
//! Los bloqueos no cambian las reglas de puntaje: solo deciden qué caras
//! pueden salir en el tiro. Como el contrato es `no_std` sin `alloc`, aquí se
//! usan tipos de tamaño fijo (`Bloqueo`, `Caras`); `lib.rs` los convierte
//! desde/hacia `soroban_sdk::Vec<u32>`.

use crate::errores::ErrorDado;
use crate::tipos::Ofertas;

/// Caras del dado.
pub const CARAS: [u32; 6] = [1, 2, 3, 4, 5, 6];
/// Máximo de caras bloqueadas en un tiro.
pub const MAX_BLOQUEOS: usize = 2;

/// Conjunto de 0, 1 o 2 caras bloqueadas, sin duplicados.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Bloqueo {
    caras: [u32; MAX_BLOQUEOS],
    n: usize,
}

impl Bloqueo {
    /// Sin bloqueos.
    pub fn ninguno() -> Self {
        Self::default()
    }

    /// Una cara bloqueada.
    pub fn una(cara: u32) -> Self {
        Self {
            caras: [cara, 0],
            n: 1,
        }
    }

    /// Dos caras bloqueadas (el llamador garantiza que son distintas).
    pub fn dos(x: u32, y: u32) -> Self {
        Self {
            caras: [x, y],
            n: 2,
        }
    }

    /// Caras bloqueadas, en el orden en que se eligieron.
    pub fn caras(&self) -> &[u32] {
        self.caras.get(..self.n).unwrap_or(&[])
    }

    /// `true` si `cara` está bloqueada.
    pub fn contiene(&self, cara: u32) -> bool {
        self.caras().contains(&cara)
    }
}

/// Caras que pueden salir en un tiro (de 4 a 6), en orden ascendente.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Caras {
    valores: [u32; 6],
    n: usize,
}

impl Caras {
    pub fn como_slice(&self) -> &[u32] {
        self.valores.get(..self.n).unwrap_or(&[])
    }

    pub fn len(&self) -> u32 {
        // n ≤ 6, siempre cabe en u32.
        u32::try_from(self.n).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

/// Caras no bloqueadas, en orden ascendente.
pub fn caras_permitidas(bloqueados: &Bloqueo) -> Caras {
    let mut caras = Caras {
        valores: [0; 6],
        n: 0,
    };
    for cara in CARAS {
        if !bloqueados.contiene(cara) {
            if let Some(hueco) = caras.valores.get_mut(caras.n) {
                *hueco = cara;
                caras.n += 1;
            }
        }
    }
    caras
}

/// Tiro a partir de un índice en `0..caras_permitidas(bloqueados).len()`.
/// En `lib.rs` el índice sale de `env.prng()`.
pub fn tiro_desde_indice(bloqueados: &Bloqueo, idx: u32) -> Result<u32, ErrorDado> {
    let caras = caras_permitidas(bloqueados);
    let i = usize::try_from(idx).map_err(|_| ErrorDado::TiroFueraDeRango)?;
    caras
        .como_slice()
        .get(i)
        .copied()
        .ok_or(ErrorDado::TiroFueraDeRango)
}

/// Genera las ofertas del siguiente tiro: 4 números distintos de 1..=6 con un
/// barajado parcial de Fisher-Yates. `sorteo(n)` debe devolver un valor en
/// `0..n` (en `lib.rs` viene de `env.prng()`; en las pruebas es determinista).
/// Se piden `sorteo(6)`, `sorteo(5)`, `sorteo(4)` y `sorteo(3)`: 360 resultados.
pub fn generar_ofertas(sorteo: &mut dyn FnMut(u32) -> u32) -> Ofertas {
    let mut pool = CARAS;
    let mut restantes: u32 = 6;
    for i in 0..4usize {
        // `% restantes` protege contra un sorteo fuera de rango: j ∈ i..6.
        let salto = sorteo(restantes) % restantes;
        let j = i + usize::try_from(salto).unwrap_or(0);
        pool.swap(i, j);
        restantes -= 1;
    }
    let [a, b, c, d, _, _] = pool;
    Ofertas { a, b, par: (c, d) }
}

/// Valida la elección de bloqueo contra las ofertas vigentes.
///
/// Válidas: vacía; un número de A, de B o del par; o los dos números del par.
/// Inválidas: combinar ofertas (A+B, A+par…), números no ofrecidos,
/// duplicados, más de 2 o fuera de 1..=6.
///
/// Errores: `BloqueoNoDisponible` si se pide bloquear sin ofertas (intento 1,
/// día nuevo o terminado); `BloqueoInvalido` en el resto de casos.
pub fn validar_eleccion(ofertas: Option<&Ofertas>, eleccion: &[u32]) -> Result<Bloqueo, ErrorDado> {
    if eleccion.is_empty() {
        return Ok(Bloqueo::ninguno());
    }
    let ofertas = ofertas.ok_or(ErrorDado::BloqueoNoDisponible)?;
    if eleccion.iter().any(|x| !CARAS.contains(x)) {
        return Err(ErrorDado::BloqueoInvalido);
    }
    let (p, q) = ofertas.par;
    match eleccion {
        [x] if [ofertas.a, ofertas.b, p, q].contains(x) => Ok(Bloqueo::una(*x)),
        [x, y] if (*x, *y) == (p, q) || (*x, *y) == (q, p) => Ok(Bloqueo::dos(*x, *y)),
        _ => Err(ErrorDado::BloqueoInvalido),
    }
}
