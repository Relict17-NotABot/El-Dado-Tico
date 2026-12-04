#![cfg(test)]
extern crate std;

use super::*;
use crate::almacenamiento::{LEDGERS_POR_DIA, TTL_ESTADO_DIA, TTL_PERSISTENTE};
use crate::errores::ErrorDado;
use crate::reglas::{
    aplicar_tiro, cerrar_dia, cerrar_pendiente, dia_de_timestamp, registrar_progreso, resultado,
    INTENTOS_POR_DIA,
};
use crate::tipos::{Cadena, DataKey, Efecto, EstadoDia, Stats, TiroPendiente};
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _, Temporary as _};
use soroban_sdk::testutils::{Address as _, Events as _, Ledger as _};
use soroban_sdk::{Address, Env};

/// 2026-12-03 12:00 hora de Costa Rica (18:00 UTC).
const MEDIODIA_CR: u64 = 1_796_320_800;

/// Lista vacía de bloqueos para `lanzar`.
fn sin_bloqueo(env: &Env) -> soroban_sdk::Vec<u32> {
    soroban_sdk::Vec::new(env)
}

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
    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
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
    assert_eq!(efecto, Efecto::InicioCadena(4, 4));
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
    // Paridades alternas y sin escalerita (6,5,4 es descendente):
    // cada tiro empieza cadena y suma su valor.
    for valor in [2, 3, 6, 5, 4] {
        let (siguiente, _) = aplicar_tiro(&estado, valor).unwrap();
        estado = siguiente;
    }
    assert_eq!(estado.intentos, INTENTOS_POR_DIA);
    assert_eq!(estado.puntaje_dia, 20);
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
    let env = Env::default();
    let salida = resultado(&actualizado, 6, efecto, sin_bloqueo(&env));
    assert_eq!(salida.dia, 9);
    assert_eq!(salida.valor, 6);
    assert_eq!(salida.puntaje_dia, 6);
    assert_eq!(salida.intentos, 1);
    assert!(!salida.fin_dia);
    assert_eq!(salida.efecto, Efecto::InicioCadena(6, 6));
    assert!(salida.bloqueados.is_empty());
}

#[test]
fn cierre_de_dia_suma_racha_solo_si_es_consecutivo() {
    let stats = Stats {
        acumulado: 20,
        mejor: 20,
        ultimo_dia: 10,
        dia_activo: 11,
        puntaje_activo: 3,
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

#[test]
fn quinto_intento_ok_y_sexto_falla_con_sin_intentos() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    for n in 1..=4 {
        let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
        assert_eq!(r.intentos, n);
        assert!(!r.fin_dia);
    }
    let quinto = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    assert_eq!(quinto.intentos, 5);
    assert!(quinto.fin_dia);
    assert_eq!(
        client.try_lanzar(&jugador, &sin_bloqueo(&client.env)),
        Err(Ok(ErrorDado::SinIntentos))
    );
}

#[test]
fn dos_jugadores_tienen_intentos_independientes() {
    let (env, client) = preparar();
    let ana = Address::generate(&env);
    let beto = Address::generate(&env);
    for _ in 0..5 {
        client.lanzar(&ana, &sin_bloqueo(&client.env));
    }
    assert!(client.try_lanzar(&ana, &sin_bloqueo(&client.env)).is_err());
    let r = client.lanzar(&beto, &sin_bloqueo(&client.env));
    assert_eq!(r.intentos, 1);
}

#[test]
fn cambio_de_dia_reinicia_los_intentos() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    for _ in 0..5 {
        client.lanzar(&jugador, &sin_bloqueo(&client.env));
    }
    assert!(client
        .try_lanzar(&jugador, &sin_bloqueo(&client.env))
        .is_err());

    // 23:59:59 hora CR del mismo día: sigue bloqueado.
    env.ledger().set_timestamp(MEDIODIA_CR + 12 * 3_600 - 1);
    assert_eq!(
        client.try_lanzar(&jugador, &sin_bloqueo(&client.env)),
        Err(Ok(ErrorDado::SinIntentos))
    );

    // Medianoche de Costa Rica: día nuevo.
    env.ledger().set_timestamp(MEDIODIA_CR + 12 * 3_600);
    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    assert_eq!(r.intentos, 1);
    assert_eq!(r.dia, dia_de_timestamp(MEDIODIA_CR).unwrap() + 1);
}

#[test]
fn lanzar_sin_autorizacion_falla() {
    let env = Env::default();
    env.ledger().set_timestamp(MEDIODIA_CR);
    let id = env.register(DadoTicoContract, ());
    let client = DadoTicoContractClient::new(&env, &id);
    let jugador = Address::generate(&env);
    assert!(client
        .try_lanzar(&jugador, &sin_bloqueo(&client.env))
        .is_err());
}

#[test]
fn lanzar_requiere_la_firma_del_jugador() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let auths = env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, jugador);
}

#[test]
fn todos_los_tiros_estan_entre_1_y_6() {
    let (env, client) = preparar();
    let mut vistos = [false; 7];
    for _ in 0..40 {
        let jugador = Address::generate(&env);
        for _ in 0..5 {
            let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
            assert!((1..=6).contains(&r.valor));
            vistos[r.valor as usize] = true;
        }
    }
    // Con 200 tiros deberían aparecer todas las caras.
    assert!(vistos[1..=6].iter().all(|v| *v));
}

#[test]
fn cerrar_pendiente_solo_cierra_dias_anteriores() {
    let stats = Stats {
        acumulado: 10,
        mejor: 10,
        ultimo_dia: 4,
        dia_activo: 5,
        puntaje_activo: 9,
    };
    // Mismo día: no se toca.
    assert_eq!(cerrar_pendiente(&stats, 5).unwrap(), stats);
    // Día siguiente: se cierra el 5 con 9 puntos (consecutivo con el 4).
    let cerrado = cerrar_pendiente(&stats, 6).unwrap();
    assert_eq!(cerrado.acumulado, 19);
    assert_eq!(cerrado.mejor, 19);
    assert_eq!(cerrado.ultimo_dia, 5);
    assert_eq!(cerrado.dia_activo, 0);
    assert_eq!(cerrado.puntaje_activo, 0);
}

#[test]
fn registrar_progreso_guarda_parcial_o_cierra() {
    let stats = Stats::default();
    let parcial = EstadoDia {
        dia: 8,
        intentos: 2,
        puntaje_dia: 7,
        cerrado: false,
        cadena: Cadena::Vacia,
        seises_seguidos: 0,
        zona_peligro: false,
        ultimo: None,
        penultimo: None,
        ofertas: crate::tipos::OfertasDia::Ninguna,
    };
    let (s1, _) = registrar_progreso(&stats, &parcial, Efecto::InicioCadena(1, 1)).unwrap();
    assert_eq!((s1.dia_activo, s1.puntaje_activo), (8, 7));

    let final_dia = EstadoDia {
        intentos: 5,
        puntaje_dia: 20,
        cerrado: true,
        ..parcial
    };
    let (s2, _) = registrar_progreso(&s1, &final_dia, Efecto::InicioCadena(1, 1)).unwrap();
    assert_eq!((s2.acumulado, s2.mejor, s2.ultimo_dia), (20, 20, 8));
    assert_eq!((s2.dia_activo, s2.puntaje_activo), (0, 0));
}

#[test]
fn consultas_reflejan_el_estado_del_jugador() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();

    assert_eq!(client.ver_estado(&jugador), EstadoDia::nuevo(hoy));
    assert_eq!(client.ver_jugador(&jugador), Stats::default());
    assert_eq!(client.ver_top().len(), 0);

    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let estado = client.ver_estado(&jugador);
    assert_eq!(estado.intentos, 1);
    assert_eq!(estado.puntaje_dia, r.puntaje_dia);
    let stats = client.ver_jugador(&jugador);
    assert_eq!(
        (stats.dia_activo, stats.puntaje_activo),
        (hoy, r.puntaje_dia)
    );
}

#[test]
fn cada_tiro_publica_un_evento() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    for _ in 0..5 {
        client.lanzar(&jugador, &sin_bloqueo(&client.env));
        let eventos = env.events().all().filter_by_contract(&client.address);
        assert_eq!(eventos.events().len(), 1);
    }
    // Un tiro rechazado no publica nada.
    assert!(client
        .try_lanzar(&jugador, &sin_bloqueo(&client.env))
        .is_err());
    assert_eq!(env.events().all().events().len(), 0);
}

/// Avanza `dias` días completos (timestamp y número de ledger).
fn avanzar_dias(env: &Env, dias: u32) {
    let ts = env.ledger().timestamp() + u64::from(dias) * 86_400;
    let seq = env.ledger().sequence() + dias * crate::almacenamiento::LEDGERS_POR_DIA;
    env.ledger().set_timestamp(ts);
    env.ledger().set_sequence_number(seq);
}

/// Juega los 5 intentos del día y devuelve el puntaje final.
fn jugar_dia(client: &DadoTicoContractClient, jugador: &Address) -> i64 {
    let mut ultimo = client.lanzar(jugador, &sin_bloqueo(&client.env));
    while !ultimo.fin_dia {
        ultimo = client.lanzar(jugador, &sin_bloqueo(&client.env));
    }
    ultimo.puntaje_dia
}

#[test]
fn racha_suma_dias_consecutivos_y_se_reinicia_si_salta_uno() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();

    let a = jugar_dia(&client, &jugador);
    let s = client.ver_jugador(&jugador);
    assert_eq!((s.acumulado, s.mejor, s.ultimo_dia), (a, a, hoy));

    avanzar_dias(&env, 1);
    let b = jugar_dia(&client, &jugador);
    let s = client.ver_jugador(&jugador);
    assert_eq!(
        (s.acumulado, s.mejor, s.ultimo_dia),
        (a + b, a + b, hoy + 1)
    );

    // Salta el día hoy+2: la racha se reinicia, el mejor se conserva.
    avanzar_dias(&env, 2);
    let c = jugar_dia(&client, &jugador);
    let s = client.ver_jugador(&jugador);
    assert_eq!(s.acumulado, c);
    assert_eq!(s.mejor, (a + b).max(c));
    assert_eq!(s.ultimo_dia, hoy + 3);
}

#[test]
fn cierre_perezoso_de_un_dia_sin_terminar() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();

    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let parcial = client
        .lanzar(&jugador, &sin_bloqueo(&client.env))
        .puntaje_dia;
    let s = client.ver_jugador(&jugador);
    assert_eq!((s.dia_activo, s.ultimo_dia, s.acumulado), (hoy, 0, 0));

    // Día siguiente: la consulta ya lo muestra cerrado, sin escribir.
    avanzar_dias(&env, 1);
    let vista = client.ver_jugador(&jugador);
    assert_eq!((vista.ultimo_dia, vista.acumulado), (hoy, parcial));
    assert_eq!(vista.dia_activo, 0);

    // El primer `lanzar` del día nuevo lo cierra de verdad y es consecutivo.
    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let s = client.ver_jugador(&jugador);
    assert_eq!(s.ultimo_dia, hoy);
    assert_eq!(s.acumulado, parcial);
    assert_eq!(s.mejor, parcial);
    assert_eq!((s.dia_activo, s.puntaje_activo), (hoy + 1, r.puntaje_dia));
    assert_eq!(client.ver_top().get(0).unwrap().mejor, parcial);
}

#[test]
fn cierre_perezoso_funciona_aunque_el_estado_temporal_haya_expirado() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();

    let parcial = client
        .lanzar(&jugador, &sin_bloqueo(&client.env))
        .puntaje_dia;
    // 10 días después: la entrada temporary del día ya superó su TTL.
    avanzar_dias(&env, 10);
    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    assert_eq!(r.intentos, 1);
    let s = client.ver_jugador(&jugador);
    assert_eq!(
        (s.ultimo_dia, s.acumulado, s.mejor),
        (hoy, parcial, parcial)
    );
}

#[test]
fn top_queda_ordenado_y_recortado_a_10() {
    let (env, client) = preparar();
    let puntajes: [i64; 12] = [40, 5, 90, 12, 77, 3, 55, 61, 18, 99, 27, 33];
    let mut jugadores = std::vec::Vec::new();
    env.as_contract(&client.address, || {
        for p in puntajes {
            let j = Address::generate(&env);
            crate::almacenamiento::registrar_top(&env, &j, p);
            jugadores.push((j, p));
        }
    });

    let top = client.ver_top();
    assert_eq!(top.len(), 10);
    let mejores: std::vec::Vec<i64> = top.iter().map(|e| e.mejor).collect();
    assert_eq!(mejores, [99, 90, 77, 61, 55, 40, 33, 27, 18, 12]);
    // Los dos más bajos (5 y 3) quedan fuera.
    for (j, p) in &jugadores {
        let dentro = top.iter().any(|e| e.jugador == *j);
        assert_eq!(dentro, *p > 5, "puntaje {p}");
    }
}

#[test]
fn top_actualiza_al_jugador_sin_duplicarlo() {
    let (env, client) = preparar();
    let ana = Address::generate(&env);
    let beto = Address::generate(&env);
    env.as_contract(&client.address, || {
        crate::almacenamiento::registrar_top(&env, &ana, 10);
        crate::almacenamiento::registrar_top(&env, &beto, 20);
        crate::almacenamiento::registrar_top(&env, &ana, 30);
    });
    let top = client.ver_top();
    assert_eq!(top.len(), 2);
    assert_eq!(
        top.get(0).unwrap(),
        EntradaTop {
            jugador: ana,
            mejor: 30
        }
    );
    assert_eq!(
        top.get(1).unwrap(),
        EntradaTop {
            jugador: beto,
            mejor: 20
        }
    );
}

#[test]
fn top_desde_partidas_reales_con_12_jugadores() {
    let (env, client) = preparar();
    for _ in 0..15 {
        let j = Address::generate(&env);
        jugar_dia(&client, &j);
    }
    // Todos cerraron su día, así que el top está lleno (también con 0).
    let top = client.ver_top();
    assert_eq!(top.len(), 10);
    for i in 1..top.len() {
        assert!(top.get(i - 1).unwrap().mejor >= top.get(i).unwrap().mejor);
    }
}

#[test]
fn un_jugador_que_cierra_el_dia_con_0_entra_al_top() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    // Tres 6 cierran el día con 0 y `mejor` sigue en 0.
    let r = provocar_tres_seises(&env, &client, &jugador, &Stats::default());
    assert!(r.fin_dia);
    assert_eq!(client.ver_jugador(&jugador).mejor, 0);
    let top = client.ver_top();
    assert_eq!(top.len(), 1);
    assert_eq!(top.get(0).unwrap().jugador, jugador);
    assert_eq!(top.get(0).unwrap().mejor, 0);

    // Un jugador con puntos queda por encima del que tiene 0.
    let otro = Address::generate(&env);
    jugar_dia(&client, &otro);
    let top = client.ver_top();
    assert_eq!(top.len(), 2);
    assert!(top.get(0).unwrap().mejor >= top.get(1).unwrap().mejor);
}

#[test]
fn un_dia_sin_cerrar_no_entra_al_top() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    assert_eq!(client.ver_top().len(), 0);
}

/// TTL (temporary, jugador, top, instancia) visto desde el contrato.
fn ttls(env: &Env, client: &DadoTicoContractClient, jugador: &Address) -> (u32, u32, u32, u32) {
    let hoy = dia_de_timestamp(env.ledger().timestamp()).unwrap();
    env.as_contract(&client.address, || {
        let s = env.storage();
        (
            s.temporary().get_ttl(&DataKey::Dia(jugador.clone(), hoy)),
            s.persistent().get_ttl(&DataKey::Jugador(jugador.clone())),
            s.persistent().get_ttl(&DataKey::Top),
            s.instance().get_ttl(),
        )
    })
}

#[test]
fn ttl_temporal_cubre_al_menos_un_dia_y_persistente_queda_extendido() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    // Un día completo para que haya `mejor` y top.
    jugar_dia(&client, &jugador);
    avanzar_dias(&env, 1);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));

    let (temp, stats, top, inst) = ttls(&env, &client, &jugador);
    assert!(temp >= LEDGERS_POR_DIA, "temporary {temp}");
    assert!(temp <= TTL_ESTADO_DIA);
    assert!(stats >= TTL_PERSISTENTE / 2, "jugador {stats}");
    assert!(top >= TTL_PERSISTENTE / 2, "top {top}");
    assert!(inst >= TTL_PERSISTENTE / 2, "instancia {inst}");
}

#[test]
fn ttl_persistente_se_renueva_al_volver_a_jugar() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let antes = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Jugador(jugador.clone()))
    });

    // 20 días después el TTL ya bajó de la mitad; un tiro lo renueva.
    avanzar_dias(&env, 20);
    let bajo = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Jugador(jugador.clone()))
    });
    assert!(bajo < antes);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let (temp, despues, _, inst) = ttls(&env, &client, &jugador);
    assert_eq!(despues, antes);
    assert!(temp >= LEDGERS_POR_DIA);
    assert!(inst >= TTL_PERSISTENTE / 2);
}

#[test]
fn ttl_nunca_supera_max_ttl_de_la_red() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(MEDIODIA_CR);
    // Red con un máximo artificialmente bajo (10 días) desde el despliegue.
    env.ledger()
        .with_mut(|l| l.max_entry_ttl = LEDGERS_POR_DIA * 10);
    let id = env.register(DadoTicoContract, ());
    let client = DadoTicoContractClient::new(&env, &id);
    let jugador = Address::generate(&env);
    jugar_dia(&client, &jugador);

    let maximo = env.as_contract(&client.address, || env.storage().max_ttl());
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();
    let (temp, stats, top, inst) = env.as_contract(&client.address, || {
        let s = env.storage();
        (
            s.temporary().get_ttl(&DataKey::Dia(jugador.clone(), hoy)),
            s.persistent().get_ttl(&DataKey::Jugador(jugador.clone())),
            s.persistent().get_ttl(&DataKey::Top),
            s.instance().get_ttl(),
        )
    });
    // Se pide 30 días pero se recorta al máximo de la red.
    assert_eq!(stats, maximo);
    assert_eq!(top, maximo);
    assert_eq!(inst, maximo);
    assert!(temp <= maximo);
}

/// Aplica tiros forzados desde un día nuevo y devuelve estado y efectos.
fn forzar(valores: &[u32]) -> (EstadoDia, std::vec::Vec<Efecto>) {
    let mut estado = EstadoDia::nuevo(1);
    let mut efectos = std::vec::Vec::new();
    for v in valores {
        let (siguiente, efecto) = aplicar_tiro(&estado, *v).unwrap();
        estado = siguiente;
        efectos.push(efecto);
    }
    (estado, efectos)
}

#[test]
fn par_de_pares_suma_el_producto_y_reinicia_la_cadena() {
    let (estado, efectos) = forzar(&[2, 4]);
    assert_eq!(estado.puntaje_dia, 2 + 8);
    assert_eq!(estado.cadena, Cadena::Vacia);
    assert_eq!(
        efectos,
        [Efecto::InicioCadena(2, 2), Efecto::ParPares(2, 4, 8)]
    );
}

#[test]
fn par_de_impares_resta_el_producto() {
    // 6 (+6), 6 (+36) = 42; 3 (+3) = 45; 5 (−15) = 30.
    let (estado, efectos) = forzar(&[6, 6, 3, 5]);
    assert_eq!(estado.puntaje_dia, 30);
    assert_eq!(estado.cadena, Cadena::Vacia);
    assert_eq!(efectos[3], Efecto::ParImpares(3, 5, -15));
}

#[test]
fn puntaje_del_dia_nunca_baja_de_cero() {
    // 3 (+3), 5 (−15) → 0, no −12.
    let (estado, _) = forzar(&[3, 5]);
    assert_eq!(estado.puntaje_dia, 0);
    // Tras el piso se sigue jugando normalmente: 5 empieza cadena.
    let (estado, _) = forzar(&[3, 5, 5]);
    assert_eq!(estado.puntaje_dia, 5);
    assert_eq!(
        estado.cadena,
        Cadena::Pendiente(TiroPendiente {
            valor: 5,
            par: false
        })
    );
}

#[test]
fn cambio_de_paridad_empieza_cadena_nueva_y_suma_su_valor() {
    let (estado, efectos) = forzar(&[2, 3]);
    assert_eq!(estado.puntaje_dia, 5);
    assert_eq!(efectos[1], Efecto::InicioCadena(3, 3));
    assert_eq!(
        estado.cadena,
        Cadena::Pendiente(TiroPendiente {
            valor: 3,
            par: false
        })
    );
    // El 3 pendiente se empareja con el siguiente impar: 5 − 3·5 → 0.
    let (estado, _) = forzar(&[2, 3, 5]);
    assert_eq!(estado.puntaje_dia, 0);
}

#[test]
fn el_producto_es_solo_contra_el_tiro_anterior() {
    // 2 (+2), 4 (+8, par completo), 6 empieza cadena (+6), 4 (+24) = 40.
    // Si fuera acumulado (2·4·6·4) daría otra cosa.
    let (estado, efectos) = forzar(&[2, 4, 6, 4]);
    assert_eq!(estado.puntaje_dia, 40);
    assert_eq!(efectos[2], Efecto::InicioCadena(6, 6));
    assert_eq!(efectos[3], Efecto::ParPares(6, 4, 24));
}

#[test]
fn dia_completo_con_cadenas() {
    // 4 (+4), 2 (+8) = 12; 3 (+3) = 15; 6 (+6) = 21; 5 (+5) = 26.
    let (estado, _) = forzar(&[4, 2, 3, 6, 5]);
    assert_eq!(estado.puntaje_dia, 26);
    assert_eq!(estado.intentos, 5);
    assert!(estado.cerrado);
    assert_eq!(aplicar_tiro(&estado, 2), Err(ErrorDado::SinIntentos));
}

#[test]
fn ver_estado_expone_la_cadena_coherente_con_cada_tiro() {
    let (env, client) = preparar();
    for _ in 0..20 {
        let jugador = Address::generate(&env);
        let mut previo = client.ver_estado(&jugador);
        assert_eq!(previo.cadena, Cadena::Vacia);
        for _ in 0..5 {
            let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
            let estado = client.ver_estado(&jugador);
            // Tras un 1, si este tiro no es 6, los puntos en riesgo se pierden.
            let base_previa = if previo.zona_peligro && r.valor != 6 {
                0
            } else {
                previo.puntaje_dia
            };
            match r.efecto {
                Efecto::InicioCadena(v, p) => {
                    assert_eq!(v, r.valor);
                    assert_eq!(estado.cadena, Cadena::Pendiente(TiroPendiente::de(v)));
                    assert_eq!(r.puntaje_dia, (base_previa + p).max(0));
                }
                Efecto::ParPares(a, v, p) | Efecto::ParImpares(a, v, p) => {
                    assert_eq!(v, r.valor);
                    let pendiente = previo.cadena.pendiente().unwrap();
                    assert_eq!(pendiente.valor, a);
                    assert_eq!(pendiente.par, v % 2 == 0);
                    assert_eq!(p.abs(), i64::from(a * v));
                    assert_eq!(estado.cadena, Cadena::Vacia);
                    assert_eq!(r.puntaje_dia, (base_previa + p).max(0));
                }
                Efecto::Uno(en_riesgo) => {
                    assert_eq!(r.valor, 1);
                    assert_eq!(en_riesgo, base_previa);
                    // Quedan en riesgo; en el último tiro se pierden ya.
                    let esperado = if r.fin_dia { 0 } else { base_previa };
                    assert_eq!(r.puntaje_dia, esperado);
                    assert_eq!(estado.cadena, Cadena::Vacia);
                    assert_eq!(estado.zona_peligro, !r.fin_dia);
                }
                Efecto::Jackpot(ganados) => {
                    assert_eq!(r.valor, 6);
                    assert!(previo.zona_peligro);
                    assert_eq!(ganados, crate::reglas::JACKPOT);
                    assert_eq!(r.puntaje_dia, base_previa + ganados);
                    assert_eq!(estado.cadena, Cadena::Vacia);
                }
                Efecto::Escalerita(puntos) => {
                    let n = previo.penultimo.unwrap();
                    assert_eq!(previo.ultimo, Some(n + 1));
                    assert_eq!(r.valor, n + 2);
                    assert_eq!(puntos, i64::from(n * (n + 1) * (n + 2)));
                    assert_eq!(r.puntaje_dia, base_previa + puntos);
                    assert_eq!(estado.cadena, Cadena::Vacia);
                    assert_eq!((estado.penultimo, estado.ultimo), (None, None));
                }
                Efecto::TresSeises(perdidos, _) => {
                    assert_eq!(r.valor, 6);
                    assert_eq!(previo.seises_seguidos, 2);
                    assert_eq!(perdidos, base_previa);
                    assert_eq!(r.puntaje_dia, 0);
                    assert!(r.fin_dia);
                }
            }
            assert_eq!(estado.puntaje_dia, r.puntaje_dia);
            if r.fin_dia {
                break;
            }
            previo = estado;
        }
    }
}

#[test]
fn paso_comun_cuenta_seises_y_consume_la_zona_de_peligro() {
    let estado = EstadoDia {
        seises_seguidos: 1,
        zona_peligro: true,
        ..EstadoDia::nuevo(2)
    };
    let con_seis = crate::reglas::paso_comun(&estado, 6).unwrap();
    assert_eq!(con_seis.seises_seguidos, 2);
    assert!(!con_seis.zona_peligro);
    assert_eq!(con_seis.intentos, 1);

    let sin_seis = crate::reglas::paso_comun(&con_seis, 4).unwrap();
    assert_eq!(sin_seis.seises_seguidos, 0);
}

#[test]
fn sale_uno_deja_los_puntos_en_riesgo_y_limpia_la_cadena_sin_perder_intentos() {
    let (estado, efectos) = forzar(&[4, 4, 1]);
    assert_eq!(estado.puntaje_dia, 20);
    assert_eq!(efectos[2], Efecto::Uno(20));
    assert_eq!(estado.cadena, Cadena::Vacia);
    assert!(estado.zona_peligro);
    assert_eq!(estado.intentos, 3);
    assert!(!estado.cerrado);
}

#[test]
fn jackpot_suma_50_y_no_deja_cadena() {
    let (estado, efectos) = forzar(&[1, 6]);
    assert_eq!(estado.puntaje_dia, 50);
    assert_eq!(efectos[1], Efecto::Jackpot(50));
    assert_eq!(estado.cadena, Cadena::Vacia);
    assert!(!estado.zona_peligro);
    assert_eq!(estado.seises_seguidos, 1);
}

#[test]
fn tres_seises_pierden_el_dia_y_la_racha_pero_no_el_mejor() {
    let (estado, efectos) = forzar(&[6, 6, 6]);
    assert_eq!(estado.puntaje_dia, 0);
    assert!(estado.cerrado);
    assert_eq!(efectos[2], Efecto::TresSeises(42, 0));
    assert_eq!(aplicar_tiro(&estado, 2), Err(ErrorDado::DiaTerminado));

    let stats = Stats {
        acumulado: 30,
        mejor: 100,
        ultimo_dia: 0,
        dia_activo: 0,
        puntaje_activo: 0,
    };
    // Mismo estado pero en el día 10, con el día 9 ya cerrado (racha viva).
    let estado = EstadoDia { dia: 10, ..estado };
    let ayer = Stats {
        ultimo_dia: 9,
        ..stats.clone()
    };
    let (cerradas, efecto) = registrar_progreso(&ayer, &estado, efectos[2].clone()).unwrap();
    assert_eq!(efecto, Efecto::TresSeises(42, 30));
    assert_eq!((cerradas.acumulado, cerradas.mejor), (0, 100));
    assert_eq!(cerradas.ultimo_dia, estado.dia);
    assert_eq!(cerradas.dia_activo, 0);

    // Cerrar dos veces el mismo día no cambia nada.
    assert_eq!(cerrar_dia(&cerradas, 99, estado.dia).unwrap(), cerradas);
    assert_eq!(
        crate::reglas::cerrar_dia_perdido(&cerradas, estado.dia).unwrap(),
        (cerradas.clone(), 0)
    );
}

#[test]
fn tres_seises_en_el_quinto_tiro_tambien_dan_dia_terminado() {
    let (estado, efectos) = forzar(&[2, 3, 6, 6, 6]);
    assert!(matches!(efectos[4], Efecto::TresSeises(_, _)));
    assert_eq!(estado.intentos, 5);
    assert_eq!(aplicar_tiro(&estado, 4), Err(ErrorDado::DiaTerminado));
}

#[test]
fn tabla_de_secuencias_de_la_fase_3() {
    // (tiros, puntaje final, día terminado)
    let casos: [(&[u32], i64, bool); 15] = [
        (&[1], 0, false),
        (&[4, 4, 1], 20, false),      // el 1 deja los 20 puntos en riesgo
        (&[4, 4, 1, 6], 70, false),   // jackpot: se conservan los 20 y +50
        (&[4, 4, 1, 3], 3, false),    // no salió 6: se pierden los 20; el 3 abre cadena
        (&[4, 4, 1, 1, 6], 50, true), // el segundo 1 ya hizo perder los 20
        (&[1, 6], 50, false),         // jackpot
        (&[1, 6, 4], 54, false),      // el 6 del jackpot no deja cadena
        (&[1, 1, 6], 50, false),      // el segundo 1 mantiene la zona
        (&[1, 3, 6], 9, false),       // el 3 consumió la zona: sin jackpot
        (&[6, 1, 6], 56, false),      // el 1 cortó la racha de seises; se salvan los 6
        (&[6, 6, 4, 6, 6], 76, true), // nunca tres 6 seguidos; cierra por 5 tiros
        (&[6, 6, 6], 0, true),        // tres 6 ganan al par de pares
        (&[1, 6, 6, 6], 0, true),     // el 6 del jackpot cuenta
        (&[4, 4, 4, 4, 1], 0, true),  // un 1 en el quinto tiro: no hay cómo salvarlos
        (&[4, 4, 4, 1, 6], 74, true), // 24 en riesgo, jackpot en el quinto tiro
    ];
    for (tiros, esperado, terminado) in casos {
        let (estado, _) = forzar(tiros);
        assert_eq!(estado.puntaje_dia, esperado, "{tiros:?}");
        assert_eq!(estado.cerrado, terminado, "{tiros:?}");
    }
    // Tras tres 6 no se puede seguir tirando ese día.
    let (estado, _) = forzar(&[1, 6, 6, 6]);
    assert_eq!(aplicar_tiro(&estado, 3), Err(ErrorDado::DiaTerminado));
    // El 1 en el quinto tiro pierde los 40 y no deja zona: el día ya cerró.
    let (estado, efectos) = forzar(&[4, 4, 4, 4, 1]);
    assert_eq!(efectos[4], Efecto::Uno(40));
    assert!(!estado.zona_peligro);
    assert_eq!(aplicar_tiro(&estado, 6), Err(ErrorDado::SinIntentos));
}

#[test]
fn exhaustiva_7776_secuencias_puntaje_acotado_y_una_escalerita_max() {
    // Máximo según las reglas: 179, con dos caminos empatados:
    // [1, 6, 4, 5, 6] → 0, 50, 54, 59, 179 (jackpot y luego escalerita 4, 5, 6)
    // [4, 5, 6, 1, 6] → 4, 9, 129, 129 en riesgo, 179 (escalerita y luego jackpot).
    const MAXIMO_DIA: i64 = 179;
    let mut maximo = (i64::MIN, [0u32; 5]);
    for n in 0..6u32.pow(5) {
        let mut tiros = [0u32; 5];
        let mut resto = n;
        for t in tiros.iter_mut() {
            *t = resto % 6 + 1;
            resto /= 6;
        }
        let mut estado = EstadoDia::nuevo(1);
        let mut escaleras = 0;
        for (i, v) in tiros.iter().enumerate() {
            match aplicar_tiro(&estado, *v) {
                Ok((siguiente, efecto)) => {
                    if matches!(efecto, Efecto::Escalerita(_)) {
                        escaleras += 1;
                    }
                    estado = siguiente;
                }
                // Solo puede fallar porque el día ya terminó por tres 6.
                Err(e) => {
                    assert_eq!(e, ErrorDado::DiaTerminado, "{tiros:?}");
                    assert!(estado.cerrado && i < 5);
                    break;
                }
            }
            assert!(estado.puntaje_dia >= 0, "{tiros:?}");
            assert!(estado.puntaje_dia <= MAXIMO_DIA, "{tiros:?}");
        }
        assert!(estado.cerrado, "{tiros:?}");
        // En 5 tiros no caben dos escaleritas (cada una consume 3 tiros nuevos).
        assert!(escaleras <= 1, "{tiros:?}");
        if estado.puntaje_dia > maximo.0 {
            maximo = (estado.puntaje_dia, tiros);
        }
    }
    std::println!("máximo del día: {} con {:?}", maximo.0, maximo.1);
    assert_eq!(maximo.0, MAXIMO_DIA);
    assert!(
        maximo.1 == [1, 6, 4, 5, 6] || maximo.1 == [4, 5, 6, 1, 6],
        "{:?}",
        maximo.1
    );
}

/// Deja al jugador con dos 6 seguidos (42 puntos) y `stats` previas, y repite
/// `lanzar` hasta que sale el tercer 6. Solo se fuerza el estado previo: el
/// tiro y el cierre los hace el contrato.
fn provocar_tres_seises(
    env: &Env,
    client: &DadoTicoContractClient,
    jugador: &Address,
    stats: &Stats,
) -> ResultadoTiro {
    let hoy = dia_de_timestamp(env.ledger().timestamp()).unwrap();
    let previo = EstadoDia {
        intentos: 2,
        puntaje_dia: 42,
        seises_seguidos: 2,
        ..EstadoDia::nuevo(hoy)
    };
    for _ in 0..200 {
        env.as_contract(&client.address, || {
            crate::almacenamiento::guardar_estado(env, jugador, &previo);
            crate::almacenamiento::guardar_stats(env, jugador, stats);
        });
        let r = client.lanzar(jugador, &sin_bloqueo(&client.env));
        if r.valor == 6 {
            return r;
        }
    }
    unreachable!("no salió un 6 en 200 intentos");
}

#[test]
fn integracion_tres_seises_cierran_el_dia_sin_tocar_el_mejor() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();
    let previas = Stats {
        acumulado: 30,
        mejor: 100,
        ultimo_dia: hoy - 1,
        dia_activo: 0,
        puntaje_activo: 0,
    };

    let r = provocar_tres_seises(&env, &client, &jugador, &previas);
    assert_eq!(r.efecto, Efecto::TresSeises(42, 30));
    assert_eq!(r.puntaje_dia, 0);
    assert!(r.fin_dia);
    assert_eq!(r.intentos, 3);

    // El resto del día responde `DiaTerminado`.
    assert_eq!(
        client.try_lanzar(&jugador, &sin_bloqueo(&client.env)),
        Err(Ok(ErrorDado::DiaTerminado))
    );
    let estado = client.ver_estado(&jugador);
    assert!(estado.cerrado);
    assert_eq!(estado.seises_seguidos, 3);

    // Racha en 0, mejor intacto, día cerrado.
    let s = client.ver_jugador(&jugador);
    assert_eq!((s.acumulado, s.mejor), (0, 100));
    assert_eq!((s.ultimo_dia, s.dia_activo), (hoy, 0));
}

#[test]
fn integracion_tres_seises_no_se_cuentan_dos_veces_al_dia_siguiente() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let hoy = dia_de_timestamp(MEDIODIA_CR).unwrap();
    let previas = Stats {
        acumulado: 30,
        mejor: 100,
        ultimo_dia: hoy - 1,
        dia_activo: 0,
        puntaje_activo: 0,
    };
    provocar_tres_seises(&env, &client, &jugador, &previas);

    // Día siguiente: no hay cierre perezoso pendiente que repetir.
    avanzar_dias(&env, 1);
    assert_eq!(client.ver_jugador(&jugador).ultimo_dia, hoy);
    let primero = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let s = client.ver_jugador(&jugador);
    assert_eq!((s.ultimo_dia, s.acumulado, s.mejor), (hoy, 0, 100));
    if !primero.fin_dia {
        assert_eq!(s.dia_activo, hoy + 1);
    }

    // Al cerrar ese día, es consecutivo con el de los tres 6: racha = su puntaje.
    let mut ultimo = primero;
    while !ultimo.fin_dia {
        ultimo = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    }
    let s = client.ver_jugador(&jugador);
    assert_eq!(s.ultimo_dia, hoy + 1);
    if !matches!(ultimo.efecto, Efecto::TresSeises(_, _)) {
        assert_eq!(s.acumulado, ultimo.puntaje_dia);
    }
    assert_eq!(s.mejor, 100.max(s.acumulado));
}

#[test]
fn historial_se_desplaza_en_cada_tiro_incluidos_el_1_y_el_jackpot() {
    let (estado, _) = forzar(&[5]);
    assert_eq!((estado.penultimo, estado.ultimo), (None, Some(5)));
    let (estado, _) = forzar(&[5, 1]);
    assert_eq!((estado.penultimo, estado.ultimo), (Some(5), Some(1)));
    let (estado, efectos) = forzar(&[5, 1, 6]);
    assert_eq!(efectos[2], Efecto::Jackpot(50));
    assert_eq!((estado.penultimo, estado.ultimo), (Some(1), Some(6)));
}

#[test]
fn regla_escalerita_solo_detecta_ascendentes_consecutivas() {
    use crate::reglas::regla_escalerita;
    assert_eq!(
        regla_escalerita(Some(2), Some(3), 4),
        Ok(Some(Efecto::Escalerita(24)))
    );
    assert_eq!(
        regla_escalerita(Some(1), Some(2), 3),
        Ok(Some(Efecto::Escalerita(6)))
    );
    assert_eq!(
        regla_escalerita(Some(4), Some(5), 6),
        Ok(Some(Efecto::Escalerita(120)))
    );
    // Descendente, con saltos, repetidos o sin historial completo: no.
    assert_eq!(regla_escalerita(Some(6), Some(5), 4), Ok(None));
    assert_eq!(regla_escalerita(Some(2), Some(4), 6), Ok(None));
    assert_eq!(regla_escalerita(Some(3), Some(3), 3), Ok(None));
    assert_eq!(regla_escalerita(None, Some(3), 4), Ok(None));
    assert_eq!(regla_escalerita(None, None, 4), Ok(None));
}

/// Como `forzar`, pero ignora el límite de 5 intentos (reinicia el contador
/// en cada paso) para probar la regla pura con secuencias más largas.
fn forzar_sin_limite(valores: &[u32]) -> (EstadoDia, std::vec::Vec<Efecto>) {
    let mut estado = EstadoDia::nuevo(1);
    let mut efectos = std::vec::Vec::new();
    for v in valores {
        estado.intentos = 0;
        let (siguiente, efecto) = aplicar_tiro(&estado, *v).unwrap();
        estado = siguiente;
        efectos.push(efecto);
    }
    (estado, efectos)
}

#[test]
fn tabla_de_secuencias_de_la_fase_4() {
    let casos: [(&[u32], i64); 12] = [
        (&[2, 3, 4], 29),          // 2 + 3 + 24
        (&[3, 4, 5], 67),          // 3 + 4 + 60
        (&[4, 5, 6], 129),         // 4 + 5 + 120
        (&[1, 2, 3], 8),           // el 1 pone 0, luego 2 + 6
        (&[4, 5, 1, 2, 3], 8),     // el 1 entra al historial
        (&[3, 4, 5, 6], 73),       // una sola escalerita; el 6 empieza cadena
        (&[4, 5, 6, 6], 135),      // 129 + 6
        (&[2, 3, 4, 3, 4, 5], 96), // se rearma con tres tiros nuevos
        (&[6, 5, 4], 15),          // descendente: sin escalerita
        (&[2, 4, 6], 16),          // con saltos: sin escalerita
        (&[6, 6, 4, 5, 6], 171),   // 42 + 4 + 5 + 120
        (&[1, 6, 4, 5, 6], 179),   // jackpot y luego escalerita
    ];
    for (tiros, esperado) in casos {
        let (estado, efectos) = forzar_sin_limite(tiros);
        assert_eq!(estado.puntaje_dia, esperado, "{tiros:?}");
        let escaleras = efectos
            .iter()
            .filter(|e| matches!(e, Efecto::Escalerita(_)))
            .count();
        let esperadas = match tiros {
            [2, 3, 4, 3, 4, 5] => 2,
            [6, 5, 4] | [2, 4, 6] => 0,
            _ => 1,
        };
        assert_eq!(escaleras, esperadas, "{tiros:?}");
    }
}

#[test]
fn escalerita_limpia_cadena_e_historial_pero_no_los_seises() {
    let (estado, efectos) = forzar(&[4, 5, 6]);
    assert_eq!(efectos[2], Efecto::Escalerita(120));
    assert_eq!(estado.cadena, Cadena::Vacia);
    assert_eq!((estado.penultimo, estado.ultimo), (None, None));
    assert_eq!(estado.seises_seguidos, 1);

    // El 6 siguiente sigue contando seises y empieza cadena (no hay pendiente).
    let (estado, efectos) = forzar(&[4, 5, 6, 6]);
    assert_eq!(efectos[3], Efecto::InicioCadena(6, 6));
    assert_eq!(estado.seises_seguidos, 2);
    assert_eq!((estado.penultimo, estado.ultimo), (None, Some(6)));
}

#[test]
fn integracion_ver_estado_muestra_historial_coherente_y_dia_nuevo_vacio() {
    let (env, client) = preparar();
    for _ in 0..20 {
        let jugador = Address::generate(&env);
        let mut previo = client.ver_estado(&jugador);
        assert_eq!((previo.penultimo, previo.ultimo), (None, None));
        loop {
            let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
            let estado = client.ver_estado(&jugador);
            if matches!(r.efecto, Efecto::Escalerita(_)) {
                assert_eq!((estado.penultimo, estado.ultimo), (None, None));
            } else {
                assert_eq!(estado.penultimo, previo.ultimo);
                assert_eq!(estado.ultimo, Some(r.valor));
            }
            if r.fin_dia {
                break;
            }
            previo = estado;
        }
    }

    // Un día nuevo empieza sin historial: no se hereda del día anterior.
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    client.lanzar(&jugador, &sin_bloqueo(&client.env));
    assert!(client.ver_estado(&jugador).penultimo.is_some());
    avanzar_dias(&env, 1);
    let nuevo = client.ver_estado(&jugador);
    assert_eq!((nuevo.penultimo, nuevo.ultimo), (None, None));
    let r = client.lanzar(&jugador, &sin_bloqueo(&client.env));
    let estado = client.ver_estado(&jugador);
    assert_eq!((estado.penultimo, estado.ultimo), (None, Some(r.valor)));
}

#[test]
fn caras_permitidas_quitan_las_bloqueadas() {
    use crate::bloqueos::{caras_permitidas, Bloqueo};
    assert_eq!(
        caras_permitidas(&Bloqueo::ninguno()).como_slice(),
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        caras_permitidas(&Bloqueo::una(1)).como_slice(),
        [2, 3, 4, 5, 6]
    );
    assert_eq!(
        caras_permitidas(&Bloqueo::dos(1, 6)).como_slice(),
        [2, 3, 4, 5]
    );
    assert_eq!(caras_permitidas(&Bloqueo::dos(6, 1)).len(), 4);
}

#[test]
fn exhaustiva_22_conjuntos_de_bloqueo_y_todos_sus_indices() {
    use crate::bloqueos::{caras_permitidas, tiro_desde_indice, Bloqueo};
    let mut conjuntos = std::vec![Bloqueo::ninguno()];
    for x in 1..=6 {
        conjuntos.push(Bloqueo::una(x));
    }
    for x in 1..=6 {
        for y in (x + 1)..=6 {
            conjuntos.push(Bloqueo::dos(x, y));
        }
    }
    assert_eq!(conjuntos.len(), 22);

    for bloqueo in conjuntos {
        let caras = caras_permitidas(&bloqueo);
        assert_eq!(caras.len() as usize, 6 - bloqueo.caras().len());
        let mut vistas = std::vec::Vec::new();
        for idx in 0..caras.len() {
            let tiro = tiro_desde_indice(&bloqueo, idx).unwrap();
            assert!((1..=6).contains(&tiro));
            assert!(!bloqueo.contiene(tiro), "{bloqueo:?} dio {tiro}");
            vistas.push(tiro);
        }
        // Se cubren todas las caras permitidas, cada una una vez.
        assert_eq!(vistas.as_slice(), caras.como_slice());
        // Un índice fuera de rango es error, no panic.
        assert_eq!(
            tiro_desde_indice(&bloqueo, caras.len()),
            Err(ErrorDado::TiroFueraDeRango)
        );
    }
}

#[test]
fn generar_ofertas_sobre_las_360_secuencias_de_sorteo() {
    use crate::bloqueos::generar_ofertas;
    let mut vistas = std::collections::BTreeSet::new();
    for r0 in 0..6 {
        for r1 in 0..5 {
            for r2 in 0..4 {
                for r3 in 0..3 {
                    let respuestas = [r0, r1, r2, r3];
                    let mut paso = 0;
                    let mut sorteo = |n: u32| {
                        // Se pide 6, 5, 4 y 3 en ese orden.
                        assert_eq!(n, 6 - paso as u32);
                        let r = respuestas[paso];
                        paso += 1;
                        r
                    };
                    let o = generar_ofertas(&mut sorteo);
                    let nums = [o.a, o.b, o.par.0, o.par.1];
                    for (i, x) in nums.iter().enumerate() {
                        assert!((1..=6).contains(x), "{o:?}");
                        assert!(!nums[i + 1..].contains(x), "repetido en {o:?}");
                    }
                    vistas.insert(nums);
                }
            }
        }
    }
    // Cada secuencia da una oferta distinta: 6·5·4·3 = 360.
    assert_eq!(vistas.len(), 360);

    // Un sorteo fuera de rango no provoca panic.
    let o = generar_ofertas(&mut |_| 99);
    let nums = [o.a, o.b, o.par.0, o.par.1];
    assert!(nums.iter().all(|x| (1..=6).contains(x)));
}

#[test]
fn validar_eleccion_acepta_casos_validos_y_rechaza_invalidos() {
    use crate::bloqueos::{validar_eleccion, Bloqueo};
    let o = crate::tipos::Ofertas {
        a: 2,
        b: 5,
        par: (1, 6),
    };
    let ok = |e: &[u32]| validar_eleccion(Some(&o), e);

    // Válidas.
    assert_eq!(ok(&[]), Ok(Bloqueo::ninguno()));
    assert_eq!(ok(&[2]), Ok(Bloqueo::una(2)));
    assert_eq!(ok(&[5]), Ok(Bloqueo::una(5)));
    assert_eq!(ok(&[1]), Ok(Bloqueo::una(1)));
    assert_eq!(ok(&[6]), Ok(Bloqueo::una(6)));
    assert_eq!(ok(&[1, 6]), Ok(Bloqueo::dos(1, 6)));
    assert_eq!(ok(&[6, 1]), Ok(Bloqueo::dos(6, 1)));

    // Inválidas.
    let invalido = Err(ErrorDado::BloqueoInvalido);
    assert_eq!(ok(&[2, 5]), invalido); // A + B
    assert_eq!(ok(&[2, 1]), invalido); // A + un número del par
    assert_eq!(ok(&[5, 6]), invalido); // B + un número del par
    assert_eq!(ok(&[3]), invalido); // no ofrecido
    assert_eq!(ok(&[4, 3]), invalido); // no ofrecidos
    assert_eq!(ok(&[1, 1]), invalido); // duplicado
    assert_eq!(ok(&[2, 2]), invalido); // duplicado
    assert_eq!(ok(&[1, 6, 2]), invalido); // más de 2
    assert_eq!(ok(&[0]), invalido); // fuera de rango
    assert_eq!(ok(&[7]), invalido); // fuera de rango
    assert_eq!(ok(&[1, 9]), invalido); // fuera de rango

    // Sin ofertas: vacía vale, cualquier bloqueo no está disponible.
    assert_eq!(validar_eleccion(None, &[]), Ok(Bloqueo::ninguno()));
    assert_eq!(
        validar_eleccion(None, &[3]),
        Err(ErrorDado::BloqueoNoDisponible)
    );
}

#[test]
fn cada_tiro_consume_las_ofertas_del_estado() {
    let estado = EstadoDia {
        ofertas: crate::tipos::OfertasDia::Disponibles(crate::tipos::Ofertas {
            a: 1,
            b: 2,
            par: (3, 4),
        }),
        ..EstadoDia::nuevo(1)
    };
    let (nuevo, _) = aplicar_tiro(&estado, 5).unwrap();
    assert_eq!(nuevo.ofertas, crate::tipos::OfertasDia::Ninguna);
}

/// Lista de bloqueos para `lanzar` a partir de un slice.
fn lista(env: &Env, caras: &[u32]) -> soroban_sdk::Vec<u32> {
    let mut v = soroban_sdk::Vec::new(env);
    for c in caras {
        v.push_back(*c);
    }
    v
}

/// Ofertas vigentes del jugador (falla si no hay).
fn ofertas_de(client: &DadoTicoContractClient, jugador: &Address) -> crate::tipos::Ofertas {
    client
        .ver_estado(jugador)
        .ofertas
        .disponibles()
        .cloned()
        .unwrap()
}

#[test]
fn integracion_intento_1_no_admite_bloqueo_y_luego_hay_ofertas() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    assert_eq!(
        client.try_lanzar(&jugador, &lista(&env, &[3])),
        Err(Ok(ErrorDado::BloqueoNoDisponible))
    );
    // No se consumió el intento.
    assert_eq!(client.ver_estado(&jugador).intentos, 0);

    let r = client.lanzar(&jugador, &sin_bloqueo(&env));
    assert!(r.bloqueados.is_empty());
    let estado = client.ver_estado(&jugador);
    assert!(estado.ofertas.disponibles().is_some());
    assert_eq!(r.ofertas, estado.ofertas);
}

#[test]
fn integracion_bloqueo_valido_nunca_deja_salir_las_caras_bloqueadas() {
    let (env, client) = preparar();
    for i in 0..50 {
        let jugador = Address::generate(&env);
        client.lanzar(&jugador, &sin_bloqueo(&env));
        let o = ofertas_de(&client, &jugador);
        let eleccion: &[u32] = match i % 5 {
            0 => &[o.a],
            1 => &[o.b],
            2 => &[o.par.0],
            3 => &[o.par.1],
            _ => &[o.par.0, o.par.1],
        };
        let r = client.lanzar(&jugador, &lista(&env, eleccion));
        assert_eq!(r.bloqueados, lista(&env, eleccion));
        assert!(!eleccion.contains(&r.valor), "{eleccion:?} dio {}", r.valor);
        assert_eq!(r.intentos, 2);
    }
}

#[test]
fn integracion_eleccion_no_ofrecida_es_invalida_y_no_consume_intento() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&env));
    let antes = client.ver_estado(&jugador);
    let o = antes.ofertas.disponibles().cloned().unwrap();
    let no_ofrecido = (1..=6)
        .find(|x| ![o.a, o.b, o.par.0, o.par.1].contains(x))
        .unwrap();

    for eleccion in [
        std::vec![no_ofrecido],
        std::vec![o.a, o.b],
        std::vec![o.par.0, o.par.0],
        std::vec![o.par.0, o.par.1, o.a],
        std::vec![9],
    ] {
        assert_eq!(
            client.try_lanzar(&jugador, &lista(&env, &eleccion)),
            Err(Ok(ErrorDado::BloqueoInvalido)),
            "{eleccion:?}"
        );
    }
    // El estado no cambió: mismo intento y mismas ofertas.
    assert_eq!(client.ver_estado(&jugador), antes);
}

#[test]
fn integracion_sin_ofertas_tras_el_quinto_tiro_y_tras_tres_seises() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    let mut r = client.lanzar(&jugador, &sin_bloqueo(&env));
    while !r.fin_dia {
        assert!(r.ofertas.disponibles().is_some());
        r = client.lanzar(&jugador, &sin_bloqueo(&env));
    }
    assert_eq!(r.ofertas, crate::tipos::OfertasDia::Ninguna);
    assert_eq!(
        client.ver_estado(&jugador).ofertas,
        crate::tipos::OfertasDia::Ninguna
    );

    let otro = Address::generate(&env);
    let r = provocar_tres_seises(&env, &client, &otro, &Stats::default());
    assert!(matches!(r.efecto, Efecto::TresSeises(_, _)));
    assert_eq!(r.ofertas, crate::tipos::OfertasDia::Ninguna);
    assert_eq!(
        client.ver_estado(&otro).ofertas,
        crate::tipos::OfertasDia::Ninguna
    );
}

#[test]
fn integracion_ofertas_de_un_dia_no_sirven_al_siguiente() {
    let (env, client) = preparar();
    let jugador = Address::generate(&env);
    client.lanzar(&jugador, &sin_bloqueo(&env));
    let o = ofertas_de(&client, &jugador);

    avanzar_dias(&env, 1);
    assert_eq!(
        client.ver_estado(&jugador).ofertas,
        crate::tipos::OfertasDia::Ninguna
    );
    assert_eq!(
        client.try_lanzar(&jugador, &lista(&env, &[o.a])),
        Err(Ok(ErrorDado::BloqueoNoDisponible))
    );
}

#[test]
fn bloquear_el_6_tras_un_1_hace_imposible_el_jackpot() {
    use crate::bloqueos::{caras_permitidas, tiro_desde_indice, Bloqueo};
    let bloqueo = Bloqueo::una(6);
    let caras = caras_permitidas(&bloqueo);
    assert!(!caras.como_slice().contains(&6));

    // Tras un 1 (zona de peligro), ninguna cara permitida da jackpot.
    let (tras_uno, _) = forzar(&[1]);
    assert!(tras_uno.zona_peligro);
    for idx in 0..caras.len() {
        let tiro = tiro_desde_indice(&bloqueo, idx).unwrap();
        let (_, efecto) = aplicar_tiro(&tras_uno, tiro).unwrap();
        assert!(!matches!(efecto, Efecto::Jackpot(_)), "tiro {tiro}");
    }
}

#[test]
fn puntos_en_riesgo_no_cuentan_si_el_dia_queda_sin_terminar() {
    // 20 puntos y luego un 1: si el jugador no vuelve a tirar, el cierre
    // perezoso no puede contarlos (no hubo 6 que los salvara).
    let (estado, efectos) = forzar(&[4, 4, 1]);
    assert_eq!(estado.puntaje_dia, 20);
    let (stats, _) = registrar_progreso(&Stats::default(), &estado, efectos[2].clone()).unwrap();
    assert_eq!(stats.puntaje_activo, 0);
    // Con el jackpot se aseguran: 70.
    let (estado, efectos) = forzar(&[4, 4, 1, 6]);
    let (stats, _) = registrar_progreso(&Stats::default(), &estado, efectos[3].clone()).unwrap();
    assert_eq!(stats.puntaje_activo, 70);
}

// ---------- Nombres ----------

fn texto(env: &Env, s: &str) -> soroban_sdk::String {
    soroban_sdk::String::from_str(env, s)
}

#[test]
fn validar_nombre_acepta_nombres_normales_y_rechaza_los_raros() {
    use crate::nombres::validar_nombre;
    let justo = "x".repeat(24);
    for ok in ["Elías", "Tico 17", "a", "ñandú_ñandú", justo.as_str()] {
        assert_eq!(validar_nombre(ok.as_bytes()), Ok(()), "{ok}");
    }
    let largo = "x".repeat(25);
    let malos: [&[u8]; 7] = [
        b"",
        largo.as_bytes(),
        b" Elias",
        b"Elias ",
        b"El\nias",
        b"El\tias",
        &[0xff, 0xfe],
    ];
    for malo in malos {
        assert_eq!(
            validar_nombre(malo),
            Err(ErrorDado::NombreInvalido),
            "{malo:?}"
        );
    }
}

#[test]
fn poner_nombre_lo_guarda_y_ver_nombres_lo_devuelve_en_orden() {
    let (env, client) = preparar();
    let a = Address::generate(&env);
    let b = Address::generate(&env);
    client.poner_nombre(&a, &texto(&env, "Elías"));
    let lista = soroban_sdk::vec![&env, b.clone(), a.clone()];
    let nombres = client.ver_nombres(&lista);
    assert_eq!(
        nombres,
        soroban_sdk::vec![&env, texto(&env, ""), texto(&env, "Elías")]
    );

    // Se puede cambiar.
    client.poner_nombre(&a, &texto(&env, "Tico"));
    assert_eq!(
        client
            .ver_nombres(&soroban_sdk::vec![&env, a.clone()])
            .get(0)
            .unwrap(),
        texto(&env, "Tico")
    );
}

#[test]
fn poner_nombre_exige_la_firma_del_jugador() {
    let (env, client) = preparar();
    let a = Address::generate(&env);
    client.poner_nombre(&a, &texto(&env, "Elías"));
    let auths = env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, a);
}

#[test]
fn poner_nombre_rechaza_nombres_invalidos_sin_guardar() {
    let (env, client) = preparar();
    let a = Address::generate(&env);
    for malo in ["", " Elías", "nombre-demasiado-largo-para-el-top", "a\nb"] {
        assert_eq!(
            client.try_poner_nombre(&a, &texto(&env, malo)),
            Err(Ok(ErrorDado::NombreInvalido)),
            "{malo:?}"
        );
    }
    assert_eq!(
        client
            .ver_nombres(&soroban_sdk::vec![&env, a])
            .get(0)
            .unwrap(),
        texto(&env, "")
    );
}

#[test]
fn ver_nombres_devuelve_como_mucho_10() {
    let (env, client) = preparar();
    let mut lista = soroban_sdk::Vec::new(&env);
    for _ in 0..15 {
        lista.push_back(Address::generate(&env));
    }
    assert_eq!(client.ver_nombres(&lista).len(), 10);
}

#[test]
fn el_nombre_queda_con_ttl_persistente_y_se_renueva_al_tirar() {
    let (env, client) = preparar();
    let a = Address::generate(&env);
    client.poner_nombre(&a, &texto(&env, "Elías"));
    let ttl = || {
        env.as_contract(&client.address, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Nombre(a.clone()))
        })
    };
    assert!(ttl() >= TTL_PERSISTENTE / 2);
    avanzar_dias(&env, 20);
    let bajo = ttl();
    client.lanzar(&a, &sin_bloqueo(&client.env));
    assert!(ttl() > bajo);
}
