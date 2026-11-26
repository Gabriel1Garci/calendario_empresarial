# Hoja de ruta — Gestio Libre (entrega del 14 de diciembre de 2026)

**Diseño:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md)

Cada rebanada entrega algo completo (base de datos + API + pantalla + pruebas) y es **una issue de GitHub**. El plan detallado de cada rebanada se escribe al empezarla, con el código real de las anteriores a la vista. Cada rebanada se trabaja en su propia rama (`rebanada-N-nombre`) y entra a `main` con un pull request que cierra su issue.

Si el tiempo se aprieta, se recorta **desde el final** (primero la 7, después la 6…), nunca a mitad de una rebanada.

| # | Rebanada (issue) | Fechas objetivo | Qué queda demostrable | Diseño |
|---|---|---|---|---|
| 0 | **Base** (#1) | 27–29 nov | `docker compose up` levanta todo; login con cookie segura; cambio obligatorio de contraseña; bloqueo tras 5 intentos; el Admin crea, edita, desactiva y desbloquea usuarios; auditoría inmutable | §3, §5, §9, §10, §6.8 |
| 1 | **Organización** (#2) | 30 nov – 1 dic | RRHH crea departamentos, asigna supervisor, configura los dos límites (regla 11: no se puede bajar por debajo de lo aprobado), horario base con tipo de jornada; feriados precargados y de RRHH; catálogos (tipos de permiso con goce por defecto, motivos de ausencia, recargos) | §6.3 (11), §6.4, §6.1 |
| 2 | **Solicitudes y cupos** (#3) | 2–4 dic | Vacaciones, permiso de día y por horas; flujo supervisor → RRHH; goce de sueldo; bloqueo de días/franjas llenos; devolución automática en la misma transacción; orden de llegada; aviso de total; cancelación | §6.1, §6.2, §6.3, §6.7 |
| 3 | **Saldo de vacaciones** (#4) | 5 dic | Cálculo 1/11 desde la fecha de ingreso; advertencia de saldo negativo; ajustes manuales con motivo; "Mi portal" | §6.5 |
| 4 | **Calendario** (#5) | 6 dic | Mes y semana, colores por tipo, alcance por rol y filtro por departamento | §7 |
| 5 | **Ausencias, tardanzas y horas extra** (#6) | 7–8 dic | Registro por el colaborador o por RRHH en su nombre; validación de RRHH; horas extra con cruce de medianoche, tramos y recargos de los arts. 33 y 36 | §6.1, §6.2, §6.6, §6.7 |
| 6 | **Planilla quincenal y recibo PDF** (#7) | 9–10 dic | Generar, recalcular y cerrar la quincena; ajustes de quincena anterior; trazabilidad por línea; recibo PDF | §6.6 |
| 7 | **Panel de Gerencia y consulta de auditoría** (#8) | 11 dic | Indicadores de §8; auditoría con filtros para RRHH y Admin | §8, §6.8 |
| 8 | **Demostración** (#9) | 12–13 dic | Datos de demostración (`seed`), pulido visual, ensayo del recorrido de la sustentación | §10, §1 |
| — | **Entrega** | 14 dic | Sustentación | |

## Pendientes que no bloquean

- (#10) Validar con el profesor las fórmulas marcadas **[A confirmar]** en §6.6 del diseño (valor del día y de la hora, ISR, art. 36, domingo y feriado). Son configurables, así que no frenan la rebanada 6.
