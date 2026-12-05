//! Patrón Fachada de módulos: la biblioteca de la API expone los módulos para que `main` y las pruebas de integración los compartan.

pub mod app;
pub mod auditoria;
pub mod auth;
pub mod calendario;
pub mod catalogos;
pub mod config;
pub mod departamentos;
pub mod error;
pub mod estado;
pub mod extractores;
pub mod fechas;
pub mod feriados;
pub mod gerencia;
pub mod horas_extra;
pub mod incidencias;
pub mod planilla;
pub mod recibos;
pub mod roles;
pub mod saldo;
pub mod solicitudes;
pub mod usuarios;
pub mod validacion;

pub use usuarios::admin_inicial::crear_admin_inicial;
