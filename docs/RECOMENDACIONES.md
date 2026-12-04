# Recomendaciones pendientes

Mejoras detectadas al cerrar la Fase 2. Se revisarán al final del proyecto para decidir si se
aplican como modificaciones.

| # | Recomendación | Estado |
|---|---|---|
| 1 | Dar visibilidad en el top a los días sin terminar | Aplicada en la Fase 7 (opción A) |
| 2 | Decidir qué hacer con `ErrorDado::EstadoInvalido` | Pendiente (mejora futura) |
| 3 | Que el efecto del 1 (Fase 3) informe los puntos perdidos | Aplicada en la Fase 3 |
| 4 | Documentar el desempate del top | Aplicada en la Fase 8 (README) |
| 5 | Exponer la versión del contrato con `version()` | Pendiente (mejora futura) |

## 1. El top tarda en enterarse de un día sin terminar

Un día que no llega a los 5 intentos solo se cierra (cierre perezoso) cuando el jugador vuelve a
llamar a `lanzar` en otro día. Hasta entonces ese puntaje no entra en el `acumulado`, el `mejor`
ni el top 10. `ver_jugador` sí lo muestra cerrado, pero solo como lectura.

- **Opción A (sin cambiar el contrato):** que el frontend anime a usar los 5 intentos y explique
  que un día incompleto cuenta cuando se vuelve a jugar.
- **Opción B (contrato):** una función `cerrar_dia(jugador)` con `require_auth` que aplique el
  cierre perezoso sin tirar el dado.

**Aplicada en la Fase 7 con la opción A:** el marcador avisa cuántos tiros quedan y que un día a
medias solo suma a la racha y al top cuando se vuelve a jugar otro día; las reglas de la página lo
explican. El contrato no cambió.

## 2. `ErrorDado::EstadoInvalido` no se usa

Está declarado en `errores.rs` pero ningún camino lo devuelve.

- Borrarlo, o reservarlo para la Fase 5 (por ejemplo, un bloqueo inválido).
- Ojo: los códigos de `#[contracterror]` forman parte de la interfaz. Si se borra, no renumerar
  los demás errores.

## 3. Que el efecto del 1 (Fase 3) informe los puntos perdidos

Cuando "sale 1" ponga el puntaje del día en 0, conviene que el `Efecto` traiga cuánto se perdió,
por ejemplo `Efecto::SaleUno(puntos_perdidos)`, para que el frontend muestre "perdiste N puntos".
Lo mismo para los tres 6 (`puntaje_dia` y `acumulado` perdidos).

**Aplicada en la Fase 3:** `Efecto::Uno(puntos_perdidos)` y
`Efecto::TresSeises(puntaje_dia_perdido, racha_perdida)`.

## 4. Documentar el desempate del top

`almacenamiento::registrar_top` inserta con `>` estricto: con el mismo `mejor`, queda primero quien
llegó antes a esa marca. Es un criterio razonable, pero no está escrito en el README.

## 5. Exponer la versión del contrato

`DataKey::Version` se guarda en la instancia (y la mantiene viva con su TTL), pero ninguna función
la lee. Una consulta `version() -> u32` permitiría al frontend comprobar que habla con el contrato
correcto tras un nuevo despliegue.
