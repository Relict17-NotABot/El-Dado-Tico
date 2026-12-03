#![no_std]
mod almacenamiento;
mod errores;
mod reglas;
mod tipos;

pub use almacenamiento::*;
pub use errores::ErrorDado;
pub use reglas::*;
pub use tipos::{Efecto, EntradaTop, EstadoDia, ResultadoTiro, Stats};

use soroban_sdk::{contract, contractimpl, vec, Env, String, Vec};

#[contract]
pub struct DadoTicoContract;

#[contractimpl]
impl DadoTicoContract {
    /// Guarda la versión en almacenamiento de instancia y le asigna TTL.
    pub fn __constructor(env: Env) {
        almacenamiento::inicializar(&env);
    }

    pub fn hello(env: Env, to: String) -> Vec<String> {
        vec![&env, String::from_str(&env, "Hello"), to]
    }
}

mod test;
