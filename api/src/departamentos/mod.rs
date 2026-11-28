//! Módulo agrupador (patrón Fachada de módulo): departamentos de la organización (rebanada 1),
//! con su horario base, supervisor y cupos de ausencia; expone las reglas puras, el SQL, el servicio y las rutas HTTP.

pub mod modelo;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
