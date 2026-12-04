# Diseño — Rebanada 6: planilla quincenal, décimo tercer mes y recibos (anexo)

**Fecha:** 2026-12-04 · **Issue:** #7 · **Aprobado por Gabriel:** 2026-12-04
**Base:** [diseño general §6.6](2026-11-26-gestio-libre-design.md). Este anexo **no repite** §6.6: lo completa y, donde choca, **manda este anexo**.
Lo marcado *[decisión técnica]* lo decidió el equipo; *[Gabriel]* lo decidió Gabriel; *[A confirmar #10]* es configurable y queda para el profesor.

## 1. Para qué

RRHH tiene que poder pagar cada quincena con lo que ya registra la app (vacaciones, permisos, ausencias, tardanzas, horas extra) y explicar cada centavo en la sustentación. El colaborador ve y descarga su recibo. Es entregable universitario (materia Tópicos), así que la trazabilidad pesa tanto como el cálculo.

## 2. Objetivos, no-objetivos, anti-objetivos

**Objetivos**
- Borrador de la quincena: generar, recalcular, revisar por persona, **cerrar** (inmutable con copia de valores).
- **Bonos** por persona en el borrador [Gabriel].
- **CSV** de la planilla para RRHH [Gabriel, cambia lo acordado antes].
- **Décimo tercer mes** en sus tres partidas, con su propia planilla y recibo [Gabriel, cambia lo acordado antes].
- **Recibo PDF** de la quincena y del XIII mes; "Mis recibos" para Colaborador, Supervisor y RRHH.
- Parámetros de ley editables por RRHH.

**No-objetivos:** ACH, liquidación/finiquito, préstamos, aportes patronales, QR/MITRADEL, planillas de años anteriores al uso de la app.

**Anti-objetivos:** que un número del recibo no se pueda rastrear a sus registros; que una quincena cerrada cambie; que algo aprobado tarde quede sin pagar o se pague dos veces; usar `f64` para dinero.

## 3. Enfoques considerados

| Enfoque | Ventaja | Costo | Elegido |
|---|---|---|---|
| **PDF en Flutter** (`pdf` + `printing`) con los valores guardados de la quincena cerrada | Mismo código en web y, después, en escritorio; maquetar es sencillo | El PDF se arma en el cliente | **Sí** [decisión técnica, aprobada] |
| PDF en Rust (`printpdf`/`genpdf`) | Una sola fuente en el servidor | Fuentes embebidas, dependencias nuevas a revisar con `cargo deny`, maquetación a mano | No |
| XIII como línea dentro de la 1.ª quincena de abril/agosto/diciembre | Menos pantallas | Mezcla CSS 9.75 % con 7.25 % y SE en el mismo recibo | No |
| **XIII como planilla aparte por partida** | Deducciones propias, recibo propio, como se paga en Panamá | Una pantalla más | **Sí** [aprobado] |

## 4. Correcciones al cálculo puro existente

El módulo `api/src/planilla/` se escribió con 30 días al mes, 15 por quincena y vacaciones en días calendario. **Se corrige a lo decidido en §6.6:**
- `dias_por_mes` = **22** (horario de 5 días) o **26** (6 días); `dias_por_quincena` = **11** o **13**. Ya existe `horas_extra::reglas::dias_por_mes(dias_laborables)`: reutilizarla, no duplicarla.
- Las vacaciones se pagan en **días laborables** del horario base (los feriados entre semana cuentan como laborables porque ya están pagados en el salario) dentro de la quincena, con tope de 11/13. El cálculo puro recibe **días ya contados**, no rangos.
- Se mantiene: `salario ordinario + vacaciones pagadas = salario_mensual / 2` al centavo; redondeo por línea, mitad lejos de cero; decimal exacto.

## 5. Reglas nuevas o precisadas

### 5.1 Quincena
- **Una sola quincena en borrador a la vez.** La primera que se genera la elige RRHH (inicio ≤ hoy); a partir de ahí, solo se genera **la siguiente** a la última cerrada. Así "cerrar en orden" se cumple solo y "la siguiente quincena abierta" no es ambigua. [decisión técnica, aprobada]
- **Se cierra cuando hoy ≥ fin de la quincena** (día de pago). Evita que un registro de un día todavía futuro cambie después del cierre. [decisión técnica]
- Al **recalcular** se vuelven a leer registros, salarios y horarios; los bonos ya cargados se conservan.
- Lo que no se puede cerrar: alguien que debe entrar **sin salario** (lista de quién falta, §6.6). Un **neto negativo** no bloquea: se muestra como advertencia en la fila.
- **Departamento y horario** de cada persona: el actual de la persona; los días se cuentan con el horario **vigente en cada fecha** (`departamentos::repo::horario_vigente`). `dias_por_mes` sale del horario vigente al inicio de la quincena (o en la fecha de ingreso, si es posterior). [decisión técnica]

### 5.2 Quién entra y desde cuándo
- Usuarios **activos** al generar/recalcular con rol Colaborador, Supervisor o RRHH (§6.6).
- **Ingreso a mitad de quincena:** se paga solo desde la fecha de ingreso: `días = laborables del horario entre el ingreso y el fin de la quincena` (tope 11/13), `salario ordinario = días × valor_día − vacaciones`. Si el ingreso es posterior al fin, no entra. Si es anterior o igual al inicio, quincena completa (= salario/2). [Gabriel]
- La **retención de ISR** de quien entra a mitad de quincena se prorratea igual: `ISR quincenal × días / días_por_quincena`. Si no, alguien con 2 días trabajados pagaría la retención completa. [decisión técnica]
- **Activo sin departamento** (sin horario): bloquea el cierre igual que la falta de salario y aparece en la lista de quién falta. [decisión técnica]
- Sin fecha de ingreso: se trata como quincena completa y se muestra advertencia. [decisión técnica]

### 5.3 Qué registros entran (solo aprobados, confirmados o validados al generar)
| Registro | Cuenta | Unidad en la quincena |
|---|---|---|
| Vacaciones aprobadas | ingreso "Vacaciones pagadas" | días laborables del rango dentro de la quincena |
| Permiso de día **sin goce** aprobado | descuento | días laborables no feriados del rango dentro de la quincena (§6.7) |
| Permiso por horas **sin goce** aprobado | descuento | horas (`hora_fin − hora_inicio`) |
| Ausencia **injustificada** | descuento | filas de `dias_incidencia` con fecha en la quincena |
| Tardanza **injustificada** | descuento | minutos |
| Horas extra **confirmadas** | ingreso | cada **tramo congelado** (`tramos_horas_extra`) cuenta en su fecha: `horas × factor_total × valor_hora` |
| Bonos | ingreso | monto que pone RRHH |

`valor_hora` usa el salario al generar y las horas de la jornada (8/7.5/7) del horario vigente en esa fecha; los **factores** son los congelados al confirmar, nunca los recalculados.

### 5.4 Trazabilidad y registros tardíos
- Cada línea de cada persona guarda **qué registros la originaron** (tipo de registro, id y fecha del día o tramo). La pantalla y el recibo muestran el resumen ("Horas extra: 3 registros, 6.5 h") y el detalle al desplegar.
- **Tardío** = un día o tramo cuya fecha cae en una quincena **cerrada** y que **no figura en ninguna planilla cerrada**. Al generar o recalcular el borrador, entra como línea **"Ajuste de quincena anterior (Q de origen)"**, ingreso o descuento según su tipo, calculado con los valores actuales. [decisión técnica, aprobada]
- **Vacaciones o permisos con goce aprobados tarde** sobre días de una quincena cerrada: esos días ya se pagaron como salario ordinario, así que **no generan ajuste de dinero** (pasar de ordinario a vacaciones no cambia el neto); quedan en la trazabilidad de la quincena abierta como "sin efecto en el pago". Un permiso **sin goce** aprobado tarde sí genera ajuste (descuento). [decisión técnica: evita pagar dos veces]
- Registros con fecha **anterior a la primera quincena** generada en la app no se pagan ni se descuentan (son de antes de usar la app).

### 5.5 Bonos [Gabriel]
- RRHH agrega, edita o quita bonos de una persona **solo en el borrador**: concepto (1–100 caracteres, dato, nunca código) y monto > 0. Se auditan.
- En el recibo: una línea **"Bonos"** con el total y, debajo, el detalle de cada bono (desglose adicional).
- **Gravables para CSS y Seguro Educativo**; **no cambian el ISR**, que se proyecta desde el salario mensual. [aprobado; A confirmar #10]
- Cuentan como devengado para el XIII mes.

### 5.6 CSV [Gabriel]
- RRHH descarga el CSV de una quincena (borrador o cerrada): una fila por persona con cédula, nombre, departamento, salario, días, cada concepto de ingreso, descuento y deducción, bonos, neto y estado.
- **Protección contra fórmulas:** toda celda de texto que empiece con `=`, `+`, `-`, `@`, tabulador o retorno se antepone con `'`. Separador coma, UTF-8 con BOM (para que Excel lea las tildes), números con punto decimal.
- Se arma en Flutter desde el JSON de la planilla y se guarda con el mismo mecanismo de descarga que el PDF (detrás de una interfaz, para no atarse al navegador). [decisión técnica]

### 5.7 Décimo tercer mes [Gabriel; reglas aprobadas]
- **Partidas:** se paga el 15 de abril (cubre 16-dic → 15-abr), el 15 de agosto (16-abr → 15-ago) y el 15 de diciembre (16-ago → 15-dic). Cada período son **8 quincenas** exactas.
- **Planilla aparte por partida**, con el mismo flujo: generar, recalcular, revisar, cerrar (inmutable). Se cierra cuando hoy ≥ fecha de pago.
- **Monto** = `devengado del período / 12`, redondeado a 2 decimales.
  - Devengado de una quincena **cerrada** = ingresos − descuentos de su recibo (incluye horas extra, bonos y ajustes).
  - Quincenas del período **anteriores a la primera quincena de la app**: se estiman como `salario_mensual / 2`, prorrateado desde la fecha de ingreso como en §5.2, y se marcan **"estimado"** en el recibo. [aprobado]
  - Quincenas del período **posteriores** a la primera de la app que no estén cerradas: el borrador se puede generar con advertencia, pero **no se puede cerrar** hasta que estén cerradas.
- **Quién entra:** los mismos de §5.2; quien no trabajó ninguna quincena del período no entra.
- **Deducciones:** CSS **7.25 %**, **sin** Seguro Educativo, **ISR 0 %** (el ISR quincenal ya proyecta salario × 13 en 26 quincenas). Los tres son porcentajes configurables sobre el monto de la partida (el ISR del XIII es un porcentaje fijo, no la tabla). [decisión técnica para el ISR] [A confirmar #10: las fuentes no coinciden en CSS ni en ISR]
- **Recibo:** muestra la partida, el período, cada quincena con su devengado (y cuáles son estimadas), el total, la división entre 12, las deducciones y el neto.
- **Stitch:** antes de construir la interfaz se diseñan en el proyecto de Stitch las pantallas **"Planilla de XIII mes – Escritorio"** y **"Recibo de XIII mes – Escritorio"** con el sistema de diseño existente.

### 5.8 Parámetros
En la tabla `configuracion` (clave `planilla`), editables por RRHH en **Catálogos**, como los recargos: CSS %, SE %, tabla ISR (tramos), meses de proyección (13), quincenas por año (26), CSS del XIII %, SE del XIII %, ISR del XIII %, nombre y RUC de la empresa para el recibo. Al **cerrar** cualquier planilla se copia la configuración usada. Cambiarlos se audita.

### 5.9 Recibos y PDF
- **Mis recibos** (Colaborador, Supervisor, RRHH): lista de recibos de planillas **cerradas** propias (quincena y XIII), ver detalle y descargar PDF. Nadie ve recibos ajenos por esta ruta; RRHH ve los de todos desde la pantalla Planilla.
- Contenido (§6.6 + Stitch, sin ACH/QR/MITRADEL/aportes patronales): empresa (nombre, RUC), colaborador (nombre, cédula, departamento, fecha de ingreso), quincena, tipo de jornada, **Ingresos** y **Deducciones y descuentos** lado a lado, bonos con su desglose, ajustes con su quincena de origen, totales, neto, **saldo de vacaciones al cierre** (copiado al cerrar).
- Todo sale de los **valores guardados** de la planilla cerrada, nunca recalculado.

### 5.10 Pantallas (referencia Stitch "Pre-nómina Quincenal – Web" y "Recibo Digital de Pago")
- **Planilla** (RRHH): selector de quincena; tarjetas de totales (bruto, descuentos, deducciones de ley, neto); avisos (sin salario, neto negativo, tardíos); tabla por persona con filtro por nombre/departamento; detalle de una persona con sus líneas, trazabilidad y bonos; botones Generar/Recalcular, Cerrar (con confirmación), Descargar CSV. Pestaña o selector para **XIII mes**.
- **Mis recibos** y el **detalle del recibo** con botón Descargar PDF.
- **Catálogos → Parámetros de planilla.**

### 5.11 Seguridad y auditoría
- Planilla, bonos, CSV, parámetros y XIII: solo **RRHH** (403 para los demás). Recibos: cada quien los suyos.
- Se audita: generar, recalcular, agregar/editar/quitar bono, cerrar, cambiar parámetros (antes y después).
- Cerrar va en **una transacción** con bloqueo de la planilla, para que dos cierres simultáneos no dupliquen nada.

## 6. Cambios fuera de la planilla que entran en esta rebanada
- **Tardanza máxima de 6 horas** (360 minutos, inclusive). Más que eso se rechaza con "Más de 6 horas de retraso se registra como ausencia." [Gabriel] Reemplaza el pendiente "topar la tardanza a la jornada".
- Mi portal: un permiso de 1 hora dice "**1 hora**" (no "1 horas").

## 7. Lo que queda al constructor
Esquema exacto de tablas (respetando inmutabilidad y trazabilidad), nombres de endpoints, paginación de la tabla, estructura de carpetas, cómo se descarga un archivo en web detrás de una interfaz, diseño fino que Stitch no cubra.

## 8. Reglas confirmadas por Gabriel (2026-12-04)
- Las **horas extra se pagan completas** y la **tardanza y la ausencia se descuentan aparte**: nunca se compensan entre sí. Tampoco en los ajustes tardíos: un registro decidido después del cierre genera dos conceptos distintos, `ajuste_ingreso` ("Ajustes a favor") y `ajuste_descuento` ("Ajustes en contra"), sin netearlos.
- **Todo número de planilla y de recibo se muestra con 2 decimales.**
