//! Módulo agrupador (patrón Fachada de módulo): panel de Gerencia de solo lectura (rebanada 7).
//! Capas: reglas puras, modelo (DTO y filas), repositorio (una consulta agregada por sección), servicio y rutas.
//! Dependencias en una sola dirección: rutas -> servicio -> {repo, reglas} y servicio -> calendario y saldo.

pub mod modelo;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;
