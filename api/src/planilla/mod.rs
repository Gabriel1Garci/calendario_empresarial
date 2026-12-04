//! Planilla quincenal (rebanada 6). Parte pura (sin base de datos ni HTTP): quincenas, configuración, deducciones de ley
//! (patrón Estrategia) y cálculo del recibo. Parte con base de datos y HTTP: modelo, repositorio, recolector de lo ya
//! decidido, presentación, servicio y rutas, con dependencias en una sola dirección:
//! rutas -> servicio -> {recolector, presentación, repo} -> cálculo puro.

pub mod calculo;
pub mod cierre;
pub mod configuracion;
pub mod decimo;
pub mod decimo_servicio;
pub mod dias;
pub mod deducciones;
pub mod modelo;
pub mod presentacion;
pub mod quincena;
pub mod recolector;
pub mod repo;
pub mod rutas;
pub mod servicio;

pub use calculo::{
    calcular_recibo, concepto_de_ajuste, redondear_monto, valor_dia, valor_hora, AjusteQuincenaAnterior, BonoCalculo, ClaseLinea,
    DatosQuincenaEmpleado, LineaRecibo, ReciboCalculado, TipoLinea,
};
pub use decimo::{calcular_decimo, DevengadoQuincena, Partida};
pub use dias::{dias_laborables_entre, dias_pagables, fechas_laborables_entre};
pub use configuracion::{ConfiguracionPlanilla, TramoIsr};
pub use deducciones::{
    calcular_css, calcular_seguro_educativo, deducciones_de_ley, impuesto_anual, retencion_isr_quincenal, DeduccionCss,
    DeduccionDeLey, DeduccionIsr, DeduccionSeguroEducativo,
};
pub use quincena::{MitadMes, Quincena};
