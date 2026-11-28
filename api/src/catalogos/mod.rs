//! Módulo agrupador (patrón Fachada de módulo): catálogos editables por RRHH (tipos de permiso y motivos de
//! incidencia) y recargos de horas extra (rebanada 1); expone el modelo, el SQL, el servicio y las rutas HTTP.

pub mod modelo;
pub mod recargos;
pub mod repo;
pub mod rutas;
pub mod servicio;
