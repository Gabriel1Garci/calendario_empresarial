//! Módulo agrupador (patrón Fachada de módulo): calendario de quién está fuera (rebanada 4).
//! Capas: reglas puras, modelo (DTO), repositorio, servicio y rutas.
//! Dependencias en una sola dirección: rutas -> servicio -> {repo, reglas}.

pub mod modelo;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
