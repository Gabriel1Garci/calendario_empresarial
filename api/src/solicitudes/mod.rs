//! Módulo agrupador (patrón Fachada de módulo): solicitudes de vacaciones y permisos (rebanada 2).
//! Capas: reglas puras, modelo (DTO y filas), repositorio, servicio, aprobaciones (cupos) y rutas.

pub mod aprobaciones;
pub mod modelo;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
