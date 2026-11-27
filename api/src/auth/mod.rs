//! Módulo agrupador (patrón Fachada de módulo): reúne todo lo relacionado con autenticación.
//! Por ahora solo contiene lógica pura (contraseñas y tokens); las sesiones y el login se agregan después.

pub mod contrasena;
pub mod token;
