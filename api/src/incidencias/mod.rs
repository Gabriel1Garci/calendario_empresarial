//! Módulo agrupador (patrón Fachada de módulo): ausencias y tardanzas validadas por RRHH (rebanada 5).
//! Capas: reglas puras, modelo (DTO y filas), repositorio, bitácora, presentación, servicio y rutas.
//! Dependencias en una sola dirección: rutas -> servicio -> {repo, bitácora, presentación}.
//! `solicitudes` solo usa `repo` (para saber si hay una ausencia); `repo` no depende de `solicitudes`.

pub mod bitacora;
pub mod modelo;
pub mod presentacion;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
