//! Módulo agrupador (patrón Fachada de módulo): Mis recibos, la consulta que cada persona hace de sus recibos de
//! planillas cerradas (rebanada 6). Dependencias en una sola dirección: rutas -> servicio -> `planilla` (repo y
//! presentación, para armar el mismo `Recibo` que ve RRHH sin recalcular nada).

pub mod rutas;
pub mod servicio;
