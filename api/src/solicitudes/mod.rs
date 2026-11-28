//! Módulo agrupador (patrón Fachada de módulo): solicitudes de vacaciones y permisos (rebanada 2).
//! Capas: reglas puras, modelo (DTO y filas), repositorio, bitácora, presentación, aprobaciones (cupos), servicio y rutas.
//! Dependencias en una sola dirección: rutas -> servicio -> aprobaciones -> {bitácora, presentación}.

pub mod aprobaciones;
pub mod bitacora;
pub mod modelo;
pub mod presentacion;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
