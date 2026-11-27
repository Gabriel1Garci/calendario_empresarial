//! Horas extra (rebanada 5): lógica pura de jornada, tramos y recargos según los arts. 30, 31, 33 y 36
//! del Código de Trabajo de Panamá. Sin base de datos ni HTTP, para probarla con pruebas unitarias.

pub mod calculo;
pub mod jornada;
pub mod recargos;

pub use calculo::{
    calcular_horas_extra, lunes_de_la_semana, redondear_a_centavos, validar_bloques, validar_fuera_de_horario,
    AcumuladoPrevio, CalendarioDepartamento, DesgloseHorasExtra, TipoDia, Tramo,
};
pub use jornada::{
    deducir_tipo_jornada, horas_de_jornada_para_planilla, horas_efectivas, maximo_diario_legal, periodo_de_hora,
    validar_horario, Periodo, TipoJornada,
};
pub use recargos::ConfiguracionRecargos;
