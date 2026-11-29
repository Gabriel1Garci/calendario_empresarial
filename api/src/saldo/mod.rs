//! Módulo agrupador (patrón Fachada de módulo): saldo de vacaciones (rebanada 3).
//! Capas: reglas puras, modelo (DTO), repositorio, servicio y rutas. `solicitudes` puede usar `saldo`, nunca al revés.

pub mod modelo;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
