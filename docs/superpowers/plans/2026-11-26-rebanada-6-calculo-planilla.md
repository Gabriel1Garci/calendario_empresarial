# Rebanada 6 — Cálculo puro de planilla quincenal

**Rama:** `rebanada-6-calculo-planilla` (issue #7)
**Diseño:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md) — §6.6 y §11

## Qué se construyó

Módulo puro `api/src/planilla/` sin dependencias de base de datos ni HTTP, pensado para probar cada fórmula numérica de §6.6 con pruebas unitarias antes de conectarlo a MariaDB y a los endpoints de la API.

### Archivos
- `api/src/planilla/mod.rs`: expone y reexporta la interfaz pública del módulo.
- `api/src/planilla/quincena.rs` (**Patrón Objeto de Valor**): `MitadMes`, `Quincena` (`nueva`, `inicio`, `fin`, `de_fecha`, `siguiente`, `contiene`, `etiqueta`) y `dias_de_rango_en_quincena`.
- `api/src/planilla/configuracion.rs` (**Patrón Objeto de Configuración**): `ConfiguracionPlanilla` y `TramoIsr`, con `Default` según §6.6 y serialización JSON para guardar una copia inmutable al cerrar cada quincena.
- `api/src/planilla/deducciones.rs` (**Patrón Estrategia**): trait `DeduccionDeLey` con `DeduccionCss`, `DeduccionSeguroEducativo`, `DeduccionIsr` y las funciones `deducciones_de_ley`, `calcular_css`, `calcular_seguro_educativo`, `impuesto_anual`, `retencion_isr_quincenal`.
- `api/src/planilla/calculo.rs`: `DatosQuincenaEmpleado`, `AjusteQuincenaAnterior`, `TipoLinea`, `LineaRecibo`, `ReciboCalculado`, `redondear_monto`, `valor_dia`, `valor_hora` y `calcular_recibo`.
- `api/src/lib.rs`: agrega `pub mod planilla;`.
- `api/Cargo.toml` y `api/Cargo.lock`: agrega `rust_decimal = { version = "=1.43.0", features = ["serde"] }` como dependencia directa (idéntica a la de `rebanada-0-base`).

## Decisiones técnicas y de redondeo

1. **Aritmética decimal exacta:** todos los montos, días, horas, minutos y porcentajes usan `rust_decimal::Decimal` (nunca `f64`).
2. **Redondeo por línea:** se redondea a 2 decimales con `RoundingStrategy::MidpointAwayFromZero` (`63.375 → 63.38`) en cada línea del recibo. `valor_dia` y `valor_hora` se conservan sin redondear y los montos multiplican antes de dividir para evitar pérdida de precisión.
3. **Salario ordinario + vacaciones:** toda quincena vale `dias_por_quincena` (15) días. Los días de vacaciones en la quincena se topan en 15 (`vacaciones_pagadas = r2(dias_vac × salario / 30)`). El salario ordinario se calcula como `r2(salario × 15 / 30) − vacaciones_pagadas` para garantizar que la suma de ambas líneas coincida exactamente al centavo con el salario quincenal.
4. **Desacoplamiento de horas extra:** la planilla recibe `monto_horas_extra`, `horas_extra` y `horas_jornada` (8 / 7.5 / 7) como `Decimal`, sin depender directamente del módulo `horas_extra`.
5. **Base gravable negativa:** CSS y Seguro Educativo devuelven `0` si `base_gravable <= 0`.

## Valores marcados [A confirmar] (configurables)

Todos viven en `ConfiguracionPlanilla` y pueden ajustarse sin tocar código cuando el profesor confirme las fórmulas:
- `dias_por_mes` (30), `dias_por_quincena` (15) y `horas_jornada` (8 / 7.5 / 7).
- `porcentaje_css` (9.75 %) y `porcentaje_seguro_educativo` (1.25 %).
- Proyección de ISR (`meses_proyeccion_isr = 13`, `quincenas_por_anio = 26`) y `tabla_isr` (0 hasta 11,000; 15 % sobre excedente de 11,000 hasta 50,000; 5,850 + 25 % sobre excedente de 50,000).
