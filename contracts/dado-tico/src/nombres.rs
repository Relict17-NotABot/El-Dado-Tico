//! Nombres visibles de los jugadores: validación pura, sin `Env`.

use crate::errores::ErrorDado;

/// Longitud máxima del nombre, en bytes UTF-8.
pub const MAX_NOMBRE: usize = 24;

/// Valida un nombre: 1 a 24 bytes de UTF-8 válido, sin caracteres de control
/// y sin espacios al inicio ni al final.
pub fn validar_nombre(bytes: &[u8]) -> Result<(), ErrorDado> {
    if bytes.is_empty() || bytes.len() > MAX_NOMBRE {
        return Err(ErrorDado::NombreInvalido);
    }
    let texto = core::str::from_utf8(bytes).map_err(|_| ErrorDado::NombreInvalido)?;
    if texto.chars().any(char::is_control) || texto.trim() != texto {
        return Err(ErrorDado::NombreInvalido);
    }
    Ok(())
}
