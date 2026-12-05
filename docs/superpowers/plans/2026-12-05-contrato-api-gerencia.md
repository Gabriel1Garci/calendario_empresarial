# Contrato de la API — Panel de Gerencia y consulta de auditoría (rebanada 7)

**Para qué:** la línea API (tareas 1 y 2), la línea Web (tareas 3 y 4) y la línea QA (tarea 5) trabajan a la vez. Este archivo es **el acuerdo fijo** entre ellas. Si la API no lo cumple, se corrige la API; si hay que cambiarlo, lo cambia solo el orquestador y avisa a todas las líneas.

- Decimales: **texto con 2 decimales** (`"12.50"`). Fechas: `"AAAA-MM-DD"`. Fecha y hora de auditoría: ISO en UTC **con `Z`** (`"2026-12-05T14:22:10.123Z"`); la web la muestra en hora de Panamá (UTC−5).
- Errores: `{"error": "<codigo>", "mensaje": "<texto para personas>"}`. Sin sesión → 401. Rol sin acceso → 403.
- `PersonaResumen` = `{ "id": 12, "nombre_completo": "Ana Pérez" }`; `DepartamentoResumen` = `{ "id": 3, "nombre": "Operaciones" }` (los de `solicitudes::modelo`).
- Decisiones de Gabriel (2026-12-05): el panel lo ven **Gerencia y RRHH**; la auditoría la consultan **RRHH y Admin**, y a RRHH **se le ocultan los eventos del Admin**.

## 1. Panel de Gerencia

`GET /api/gerencia/panel?anio=2026&mes=11&departamento_id=3` — roles `gerencia`, `rrhh` (el resto 403). Todos los parámetros son opcionales: sin `anio`/`mes` se usa el mes de hoy (Panamá); sin `departamento_id`, toda la empresa.

Errores: 400 `periodo_invalido` (mes fuera de 1–12, año fuera de 2000–2100, o solo uno de los dos); 404 `departamento_no_existe`.

```jsonc
{
  "periodo": { "anio": 2026, "mes": 11, "desde": "2026-11-01", "hasta": "2026-11-30" },
  "hoy": "2026-12-05",
  "departamentos": [DepartamentoResumen],          // todos, por nombre, para el filtro
  "fuera_hoy": [{                                  // solo departamentos con alguien fuera; por nombre
    "departamento": DepartamentoResumen,
    "vacaciones": [PersonaResumen], "permisos": [PersonaResumen], "ausencias": [PersonaResumen]
  }],
  "ranking": [{
    "persona": PersonaResumen,
    "departamento": DepartamentoResumen,          // null si no tiene
    "ausencias_justificadas": 2, "ausencias_injustificadas": 1,   // días
    "tardanzas": 3, "minutos_tardanza": 75,
    "dias_permiso": "1.00", "horas_permiso": "3.50"
  }],
  "horas_extra": [{ "departamento": "Operaciones", "horas": "12.50", "monto_pagado": "180.25" }],
  "saldos": {                                     // departamento: null si la persona no tiene
    "mas_de_30": [{ "persona": PersonaResumen, "departamento": DepartamentoResumen, "disponibles": "34.50" }],
    "negativos": [{ "persona": PersonaResumen, "departamento": DepartamentoResumen, "disponibles": "-2.00" }]
  },
  "pendientes": {
    "total": 5, "mas_de_2_dias": 2,
    "antiguas": [{ "id": 40, "persona": PersonaResumen, "departamento": DepartamentoResumen,
                   "tipo": "vacaciones", "estado": "pendiente_rrhh", "enviada_en": "2026-12-01T13:00:00.000Z", "dias_esperando": 4 }]
  }
}
```

Reglas (las aplica la API):
- **Hoy, no el período:** `fuera_hoy`, `saldos` y `pendientes` miran el estado de hoy; el período (`anio`/`mes`) solo mueve `ranking` y `horas_extra`.
- `fuera_hoy`: lo mismo que el calendario de ese día para Gerencia (se reutiliza `calendario::servicio::calendario` con `desde = hasta = hoy`): vacaciones aprobadas; permisos aprobados de día o por horas en los días que ocupan cupo (van juntos en `permisos`); ausencias validadas por RRHH. Tardanzas y horas extra no cuentan. Sin tipo de permiso ni motivo. Una persona aparece una vez por lista. Departamento = el del evento.
- `ranking`: solo registros decididos con fecha dentro del período. Ausencias = **días** (`dias_incidencia`) de ausencias `justificada`/`injustificada`; tardanzas = cantidad de tardanzas decididas (ambos estados) y suma de sus `minutos`; `dias_permiso` = días completos de cupo (`franja_inicio` NULL) de permisos de día aprobados; `horas_permiso` = franjas de 30 min de permisos por horas aprobados × 0.5. Solo personas con algo > 0. Departamento y filtro = **departamento actual** de la persona. Orden: ausencias (just. + injust.) ↓, tardanzas ↓, minutos ↓, horas de permiso + días de permiso ↓, nombre ↑.
- `horas_extra`: de las **planillas de quincena cerradas** cuyo `inicio` cae en el período; agrupado por el texto `recibos.departamento` (copia al cerrar; `null` → `"Sin departamento"`). `horas` = suma de `cantidad` y `monto_pagado` = suma de `monto` de las líneas `horas_extra`, más las líneas `ajuste` cuyos orígenes son todos `tramo_horas_extra`. Con filtro de departamento: solo el grupo cuyo texto es el nombre actual de ese departamento. Orden por nombre.
- `saldos`: personas **activas** con rol colaborador, supervisor o RRHH (`saldo::repo::saldos_de` + `saldo::servicio::saldo_calculado`). `mas_de_30`: disponibles > 30, de mayor a menor; `negativos`: disponibles < 0, de menor a mayor. Filtro = departamento actual.
- `pendientes`: solicitudes `pendiente_supervisor` o `pendiente_rrhh` (filtro = `solicitudes.departamento_id`). `dias_esperando` = días completos desde `enviada_en` (UTC) hasta ahora. **Más de 2 días = más de 48 horas** (justo 48 h no cuenta). `antiguas` = las de más de 48 h, la más vieja primero.

## 2. Consulta de auditoría

`GET /api/auditoria?pagina=1&por_pagina=20&persona_id=12&desde=2026-12-01&hasta=2026-12-05&tipo=solicitudes` — roles `rrhh`, `admin`. Todos opcionales. Orden: más reciente primero (`id` descendente).

- `pagina` ≥ 1 (defecto 1) → si no, 400 `pagina_invalida`; `por_pagina` 1–100 (defecto 20) → si no, 400 `por_pagina_invalido`.
- `desde`/`hasta`: días de **Panamá**, ambos incluidos (`hasta` cubre hasta las 23:59:59.999 de Panamá). `desde` > `hasta` → 400 `rango_invalido`.
- `persona_id`: eventos **hechos por** la persona (`usuario_id`), **a nombre de** ella (`en_nombre_de`) o **sobre su usuario** (`entidad = 'usuario'` y `entidad_id` = su id).
- `tipo`: una categoría de la tabla de abajo; otro valor → 400 `tipo_invalido`.
- **RRHH no ve al Admin:** para RRHH se excluyen los eventos cuyo `usuario_id`, `en_nombre_de` o (`entidad = 'usuario'`, `entidad_id`) es un usuario con rol `admin`. Afecta también `total`. Si RRHH filtra por el id de un Admin, la página sale vacía (no 404).

```jsonc
{
  "eventos": [{
    "id": 981,
    "fecha_hora": "2026-12-05T14:22:10.123Z",
    "accion": "solicitud_aprobada", "accion_texto": "Solicitud aprobada", "categoria": "solicitudes",
    "entidad": "solicitud", "entidad_id": "40",
    "actor": { "id": 5, "nombre_completo": "Rosa Recursos", "rol": "rrhh" },   // null: sistema o correo inexistente
    "en_nombre_de": PersonaResumen,                                             // o null
    "ip": "127.0.0.1",                                                           // o null
    "valor_anterior": { "estado": "pendiente_rrhh" }, "valor_nuevo": { "estado": "aprobada" }  // JSON tal cual, o null
  }],
  "pagina": 1, "por_pagina": 20, "total": 134, "total_paginas": 7
}
```

`GET /api/auditoria/personas` — roles `rrhh`, `admin` → `[{ "id", "nombre_completo", "rol" }]`, todos los usuarios (activos o no) por apellido y nombre; **para RRHH sin los Admin**. Sirve para el filtro "Persona".

### Categorías y textos de acción (`accion` → `accion_texto`)

| `categoria` | Texto en la web | `accion` → `accion_texto` |
|---|---|---|
| `sesion` | Sesión | `login_exitoso` Inicio de sesión · `login_fallido` Inicio de sesión fallido · `logout` Cierre de sesión · `usuario_bloqueado` Usuario bloqueado por intentos · `contrasena_cambiada` Contraseña cambiada |
| `usuarios` | Usuarios | `admin_inicial_creado` Administrador inicial creado · `usuario_creado` Usuario creado · `usuario_editado` Usuario editado · `usuario_desactivado` Usuario desactivado · `usuario_activado` Usuario activado · `usuario_desbloqueado` Usuario desbloqueado · `contrasena_temporal_asignada` Contraseña temporal asignada |
| `organizacion` | Organización | `supervisor_quitado` Supervisor quitado · `departamento_creado` Departamento creado · `departamento_editado` Departamento editado · `limites_cambiados` Límites cambiados · `horario_cambiado` Horario cambiado · `feriado_creado` Feriado creado · `feriado_editado` Feriado editado · `tipo_permiso_creado` Tipo de permiso creado · `tipo_permiso_editado` Tipo de permiso editado · `motivo_creado` Motivo de ausencia creado · `motivo_editado` Motivo de ausencia editado · `recargos_cambiados` Recargos de horas extra cambiados |
| `solicitudes` | Solicitudes | `solicitud_creada` Solicitud enviada · `solicitud_reenviada` Solicitud reenviada · `solicitud_cancelada` Solicitud cancelada · `solicitud_aprobada_supervisor` Solicitud aprobada por el supervisor · `solicitud_aprobada` Solicitud aprobada · `solicitud_rechazada` Solicitud rechazada · `solicitud_devuelta` Solicitud devuelta |
| `incidencias` | Ausencias y tardanzas | `incidencia_registrada` Ausencia o tardanza registrada · `incidencia_decidida` Ausencia o tardanza validada |
| `horas_extra` | Horas extra | `horas_extra_registradas` Horas extra registradas · `horas_extra_aprobadas_supervisor` Horas extra aprobadas por el supervisor · `horas_extra_confirmadas` Horas extra confirmadas · `horas_extra_rechazadas` Horas extra rechazadas |
| `saldo` | Saldo | `saldo_ajustado` Saldo ajustado |
| `planilla` | Planilla | `planilla_generada` Planilla generada · `planilla_recalculada` Planilla recalculada · `bono_creado` Bono agregado · `bono_editado` Bono editado · `bono_quitado` Bono quitado · `planilla_cerrada` Planilla cerrada · `parametros_planilla_cambiados` Parámetros de planilla cambiados |

Una `accion` que no esté en la tabla sale con `categoria: "otros"` y `accion_texto` = la propia `accion` (no se filtra por `otros`).

## 3. Textos fijos de la interfaz (Web los usa tal cual; QA los busca por rol y texto)

- **Menú:** desplegable **Reportes** con *Panel de Gerencia* (gerencia y RRHH, ruta `/gerencia`) y *Auditoría* (RRHH y Admin, ruta `/auditoria`). Admin: Inicio, Usuarios, Reportes [Auditoría]. Gerencia: Inicio, Calendario, Reportes [Panel de Gerencia].
- **Panel:** título **"Panel de Gerencia"**; desplegables **"Departamento"** (primera opción *Todos los departamentos*), **"Año"** y **"Mes"** (meses con su nombre, *Noviembre*). Tarjetas: **"Fuera hoy"** (número de personas), **"Solicitudes pendientes"** (total, debajo *N con más de 2 días*), **"Saldo mayor a 30 días"** y **"Saldo negativo"** (número de personas).
  - Sección **"Fuera hoy"**: una fila por departamento con **"Vacaciones"**, **"Permisos"** y **"Ausencias"** (nombres separados por coma). Vacío: *Nadie está fuera hoy.*
  - Sección **"Ranking por persona"**: columnas **Persona, Departamento, Ausencias justificadas, Ausencias injustificadas, Tardanzas, Minutos de tardanza, Días de permiso, Horas de permiso**. Vacío: *Sin registros en el período.*
  - Sección **"Horas extra por departamento"**: columnas **Departamento, Horas, Monto pagado** (monto con `B/.`). Vacío: *Sin horas extra pagadas en el período.*
  - Sección **"Saldos de vacaciones"**: dos listas **"Más de 30 días"** y **"Saldo negativo"** con persona, departamento y días. Vacías: *Nadie tiene más de 30 días.* / *Nadie tiene saldo negativo.*
  - Sección **"Solicitudes con más de 2 días"**: columnas **Persona, Departamento, Tipo, Estado, Enviada, Días esperando**. Vacío: *No hay solicitudes con más de 2 días.* Tipo: *Vacaciones*, *Permiso de día*, *Permiso por horas*; estado: *Pendiente supervisor*, *Pendiente RRHH*.
- **Auditoría:** título **"Auditoría"**; filtros **"Persona"** (primera opción *Todas las personas*), **"Tipo"** (primera opción *Todos los tipos*, luego los textos de la tabla de categorías), **"Desde"** y **"Hasta"** (mismo campo de fecha que el formulario de ausencias), botón **"Limpiar filtros"**. Los filtros se aplican al cambiar y vuelven a la página 1.
  - Tabla: columnas **Fecha y hora** (Panamá, `05/12/2026 09:22`), **Acción** (`accion_texto`), **Tipo**, **Quién** (nombre y rol, o *Sistema*), **A nombre de** (o vacío), **IP**, **Detalle** (botón **"Ver"** si hay valor anterior o nuevo).
  - Diálogo de detalle (`AlertDialog`): título = `accion_texto`; una fila por clave con **"Antes"** y **"Después"**; botón **"Cerrar"**.
  - Paginación: botones **"Anterior"** y **"Siguiente"** y el texto **"Página X de Y"**. Vacío: *No hay eventos con estos filtros.*

### Precisiones (2026-12-05, tarea 1)
- En `saldos.mas_de_30` y `saldos.negativos`, `departamento` puede ser `null` (persona sin departamento), como en `ranking`. La web muestra *Sin departamento*.
- Un `ajuste` sin orígenes no suma en `horas_extra` (todo ajuste tardío trae sus orígenes).
