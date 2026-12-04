//! Horas extra (rebanada 5). Parte pura (sin base de datos ni HTTP, probada con pruebas unitarias): jornada, tramos y
//! recargos según los arts. 30, 31, 33 y 36 del Código de Trabajo de Panamá (`calculo`, `jornada`, `recargos`) y las
//! reglas del registro (`reglas`). Parte con base de datos y HTTP: modelo, repositorio, bitácora, desglose, presentación,
//! servicio, aprobaciones y rutas, con dependencias en una sola dirección:
//! rutas -> {servicio, aprobaciones} -> {desglose, presentación, repo, bitácora} -> reglas y cálculo puro.

pub mod aprobaciones;
pub mod bitacora;
pub mod calculo;
pub mod desglose;
pub mod jornada;
pub mod modelo;
pub mod presentacion;
pub mod recargos;
pub mod reglas;
pub mod repo;
pub mod rutas;
pub mod servicio;

pub use calculo::{
    calcular_horas_extra, lunes_de_la_semana, redondear_a_centavos, validar_bloques, validar_fuera_de_horario,
    AcumuladoPrevio, CalendarioDepartamento, DesgloseHorasExtra, TipoDia, Tramo,
};
pub use jornada::{
    deducir_tipo_jornada, horas_de_jornada_para_planilla, horas_efectivas, maximo_diario_legal, periodo_de_hora,
    validar_horario, Periodo, TipoJornada,
};
pub use recargos::ConfiguracionRecargos;
