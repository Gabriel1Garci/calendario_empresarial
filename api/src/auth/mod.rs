//! Módulo agrupador (patrón Fachada de módulo): reúne todo lo relacionado con autenticación.
//! Contraseñas, tokens, sesiones, límite por IP, middleware (CSRF y usuario actual) y las rutas de login.

pub mod contrasena;
pub mod limitador;
pub mod middleware;
pub mod rutas;
pub mod servicio;
pub mod sesion;
pub mod token;
