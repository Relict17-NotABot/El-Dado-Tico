#![cfg(test)]

use super::*;
use crate::errores::ErrorDado;
use crate::reglas::{aplicar_tiro, cerrar_dia, dia_de_timestamp, resultado, INTENTOS_POR_DIA};
use crate::tipos::{Efecto, EstadoDia, Stats};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, Env};

/// 2026-12-03 12:00 hora de Costa Rica (18:00 UTC).
const MEDIODIA_CR: u64 = 1_796_320_800;

fn preparar() -> (Env, DadoTicoContractClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(MEDIODIA_CR);
    let id = env.register(DadoTicoContract, ());
    let client = DadoTicoContractClient::new(&env, &id);
    (env, client)
}

#[test]
fn lanzar_devuelve_un_tiro_y_suma_al_puntaje() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let r = client.lanzar(&jugador);
    assert!((1..=6).contains(&r.valor));
    assert_eq!(r.intentos, 1);
    assert_eq!(r.puntaje_dia, i64::from(r.valor));
}

#[test]
fn dia_cr_empieza_a_las_6h_utc() {
    assert_eq!(dia_de_timestamp(21_599), Ok(0));
    assert_eq!(dia_de_timestamp(21_600), Ok(0));
    assert_eq!(dia_de_timestamp(108_000), Ok(1));
    assert_eq!(dia_de_timestamp(108_000 + 86_399), Ok(1));
    assert_eq!(dia_de_timestamp(108_000 + 86_400), Ok(2));
}

#[test]
fn tiro_simple_suma_valor_al_puntaje() {
    let inicial = EstadoDia::nuevo(7);
    let (actualizado, efecto) = aplicar_tiro(&inicial, 4).unwrap();
    assert_eq!(actualizado.dia, 7);
    assert_eq!(actualizado.intentos, 1);
    assert_eq!(actualizado.puntaje_dia, 4);
    assert!(!actualizado.cerrado);
    assert_eq!(efecto, Efecto::PuntajeSimple(4, 4));
}

#[test]
fn tiros_fuera_de_rango_devuelven_error_propio() {
    let estado = EstadoDia::nuevo(1);
    assert_eq!(aplicar_tiro(&estado, 0), Err(ErrorDado::TiroFueraDeRango));
    assert_eq!(aplicar_tiro(&estado, 7), Err(ErrorDado::TiroFueraDeRango));
}

#[test]
fn reglas_cierran_en_el_quinto_tiro_y_rechazan_el_sexto() {
    let mut estado = EstadoDia::nuevo(3);
    for valor in 1..=INTENTOS_POR_DIA {
        let (siguiente, _) = aplicar_tiro(&estado, valor).unwrap();
        estado = siguiente;
    }
    assert_eq!(estado.intentos, 5);
    assert_eq!(estado.puntaje_dia, 15);
    assert!(estado.cerrado);
    assert_eq!(aplicar_tiro(&estado, 6), Err(ErrorDado::SinIntentos));

    let cerrado_antes = EstadoDia {
        cerrado: true,
        ..EstadoDia::nuevo(3)
    };
    assert_eq!(
        aplicar_tiro(&cerrado_antes, 2),
        Err(ErrorDado::DiaTerminado)
    );
}

#[test]
fn resultado_publica_valor_efecto_y_fin_de_dia() {
    let inicial = EstadoDia::nuevo(9);
    let (actualizado, efecto) = aplicar_tiro(&inicial, 6).unwrap();
    let salida = resultado(&actualizado, 6, efecto);
    assert_eq!(salida.dia, 9);
    assert_eq!(salida.valor, 6);
    assert_eq!(salida.puntaje_dia, 6);
    assert_eq!(salida.intentos, 1);
    assert!(!salida.fin_dia);
    assert_eq!(salida.efecto, Efecto::PuntajeSimple(6, 6));
}

#[test]
fn cierre_de_dia_suma_racha_solo_si_es_consecutivo() {
    let stats = Stats {
        acumulado: 20,
        mejor: 20,
        ultimo_dia: 10,
        dia_activo: 10,
    };
    let consecutivo = cerrar_dia(&stats, 7, 11).unwrap();
    assert_eq!(consecutivo.acumulado, 27);
    assert_eq!(consecutivo.mejor, 27);
    assert_eq!(consecutivo.ultimo_dia, 11);
    assert_eq!(consecutivo.dia_activo, 0);

    let saltado = cerrar_dia(&stats, 7, 13).unwrap();
    assert_eq!(saltado.acumulado, 7);
    assert_eq!(saltado.mejor, 20);
    assert_eq!(saltado.ultimo_dia, 13);
}
