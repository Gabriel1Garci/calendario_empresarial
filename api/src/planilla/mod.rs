//! Lógica pura de la planilla quincenal (sin base de datos ni HTTP): quincenas, configuración,
//! deducciones de ley (patrón Estrategia) y cálculo del recibo de cada empleado.

pub mod calculo;
pub mod configuracion;
pub mod decimo;
pub mod dias;
pub mod deducciones;
pub mod quincena;

pub use calculo::{
    calcular_recibo, redondear_monto, valor_dia, valor_hora, AjusteQuincenaAnterior, BonoCalculo, ClaseLinea,
    DatosQuincenaEmpleado, LineaRecibo, ReciboCalculado, TipoLinea,
};
pub use decimo::{calcular_decimo, DevengadoQuincena, Partida};
pub use dias::{dias_laborables_entre, dias_pagables};
pub use configuracion::{ConfiguracionPlanilla, TramoIsr};
pub use deducciones::{
    calcular_css, calcular_seguro_educativo, deducciones_de_ley, impuesto_anual, retencion_isr_quincenal, DeduccionCss,
    DeduccionDeLey, DeduccionIsr, DeduccionSeguroEducativo,
};
pub use quincena::{dias_de_rango_en_quincena, MitadMes, Quincena};
