# Rebanada 5 — Cálculo puro de horas extra (arts. 30, 31, 33 y 36)

**Rama:** `rebanada-5-calculo-horas-extra` (issue #6)
**Diseño:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md) — §6.1, §6.4, §6.6 y §11

## Qué se construyó

Módulo puro `api/src/horas_extra/` sin dependencias de base de datos ni HTTP, que deduce el tipo de jornada, valida bloques y horario, parte los registros de horas extra por tramos y calcula sus recargos con aritmética decimal exacta.

### Archivos
- `api/src/horas_extra/mod.rs`: expone y reexporta la interfaz pública del módulo.
- `api/src/horas_extra/jornada.rs`: `TipoJornada`, `Periodo`, `periodo_de_hora`, `deducir_tipo_jornada`, `horas_efectivas`, `maximo_diario_legal`, `horas_de_jornada_para_planilla` y `validar_horario`.
- `api/src/horas_extra/recargos.rs` (**Patrón Estrategia por configuración**): `ConfiguracionRecargos` con `Default`, `factor_art33` y `recargo_del_dia`, serializable en JSON para que RRHH pueda editar los recargos sin tocar código.
- `api/src/horas_extra/calculo.rs`: `TipoDia`, `CalendarioDepartamento`, `AcumuladoPrevio`, `Tramo`, `DesgloseHorasExtra`, `lunes_de_la_semana`, `redondear_a_centavos`, `validar_bloques`, `validar_fuera_de_horario` y `calcular_horas_extra`.
- `api/src/lib.rs`: agrega `pub mod horas_extra;`.
- `api/Cargo.toml` y `api/Cargo.lock`: agrega `rust_decimal = { version = "=1.43.0", features = ["serde"] }` como dependencia directa (idéntica a la de `rebanada-0-base`).

## Decisiones técnicas

1. **Cortes de tramo automáticos:** cada registro se corta en `00:00`, `06:00`, `18:00` y en el instante exacto en que se alcanza el tope diario (3 h) o semanal (9 h, lunes a domingo) del art. 36. Al cruzar medianoche, los tramos posteriores cuentan en la fecha y semana siguientes.
2. **Validación fuera de horario con turnos nocturnos:** `validar_fuera_de_horario` revisa también el turno iniciado el día anterior por si cruza medianoche. En días de descanso o feriados se permite cualquier hora.
3. **Redondeo:** cada tramo redondea su `monto` a 2 decimales con `RoundingStrategy::MidpointAwayFromZero` y `total_monto` suma los montos ya redondeados.
4. **Advertencia no bloqueante:** superar los topes del art. 36 nunca bloquea el registro; agrega una advertencia clara en `DesgloseHorasExtra.advertencias`.

## Valores marcados [A confirmar] (configurables)

Todos viven en `ConfiguracionRecargos`:
- Factores del art. 33 por tipo de jornada y período (`1.25`, `1.50`, `1.75`).
- Recargo de domingo o día de descanso (`0.50`) y feriado (`1.50`), combinados como `factor_art33 × (1 + recargo_dia)`.
- Tope diario (`3 h`), tope semanal (`9 h`) y factor adicional del art. 36 (`1.75`), aplicado como `× 1.75` sobre el factor del tramo.
