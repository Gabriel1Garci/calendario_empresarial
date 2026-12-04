# Contrato de la API — planilla, XIII mes y recibos (rebanada 6)

**Para qué:** la línea Web (tareas 6 y 7) y la línea QA (tarea 8) trabajan en paralelo con la línea API (tareas 3 y 4). Este archivo es **el acuerdo fijo** entre ellas. Si la API no lo cumple, se corrige la API; si hay que cambiarlo, lo cambia solo el orquestador y avisa a todas las líneas.

- Tareas 2 (hecha): rutas marcadas **[hecha]**, tomadas del código real (`api/src/planilla/{rutas,modelo}.rs`). Tareas 3 y 4: **[pendiente]**.
- Decimales: **texto** (`"440.00"`, `"0.0975"`). Fechas: `"AAAA-MM-DD"`. Errores: `{"error": "<codigo>", "mensaje": "<texto para personas>"}` (+ `"detalle"` donde se indica).
- Todas las escrituras llevan la cabecera `X-Gestio: 1` (como el resto de la app). Sin sesión → 401.
- `clase` de una línea: `salario_ordinario | vacaciones | horas_extra | bonos | ajuste | ausencia | tardanza | permiso_horas | permiso_dia | css | seguro_educativo | isr | decimo`. `tipo`: `ingreso | descuento | deduccion`.
- `etiqueta`: quincena `"1–15 nov 2026"` / `"16–30 nov 2026"`; XIII `"XIII mes – 3.ª partida 2026"`.

## Objetos

```jsonc
// PlanillaResumen
{ "id": 7, "tipo": "quincena", "etiqueta": "1–15 oct 2026", "inicio": "2026-10-01", "fin": "2026-10-15", "estado": "borrador" } // tipo: quincena|decimo; estado: borrador|cerrada

// PersonaResumen
{ "id": 12, "nombre_completo": "Ana Pérez" }

// ReciboResumen (una fila de la tabla)
{
  "persona": { "id": 12, "nombre_completo": "Ana Pérez", "cedula": "8-123-456" },
  "departamento": "Operaciones",            // null si no tiene
  "salario_mensual": "880.00",              // null si no tiene
  "dias_pagables": "11.00",
  "conceptos": { "salario_ordinario": "320.00", "vacaciones": "120.00", "css": "42.90", "seguro_educativo": "5.50", "isr": "2.54" }, // clase → monto, solo las que tiene
  "total_ingresos": "440.00", "total_descuentos": "0.00",
  "deducciones": "50.94",                   // css + seguro_educativo + isr
  "neto": "389.06",
  "advertencias": ["Sin salario: no se calculó."]
}

// PlanillaDetalle
{
  "id": 7, "tipo": "quincena", "etiqueta": "1–15 oct 2026", "inicio": "2026-10-01", "fin": "2026-10-15", "estado": "borrador",
  "totales": { "ingresos": "…", "descuentos": "…", "deducciones": "…", "neto": "…" },
  "avisos": { "sin_salario": [PersonaResumen], "sin_departamento": [PersonaResumen], "neto_negativo": [PersonaResumen], "quincenas_sin_cerrar": ["1–15 dic 2026"] },
  "recibos": [ReciboResumen]
}

// Recibo (detalle de una persona; mismo objeto en /api/planillas/.../recibos/... y en /api/recibos/{id})
{
  "planilla": PlanillaResumen,
  "empresa": { "nombre": "Gestio Libre S.A.", "ruc": "" },
  "persona": { "nombre_completo": "Ana Pérez", "cedula": "8-123-456", "departamento": "Operaciones", "fecha_ingreso": "2024-03-01" },
  "salario_mensual": "880.00", "tipo_jornada": "diurna", "dias_pagables": "11.00",
  "lineas": [{
    "clase": "horas_extra", "tipo": "ingreso", "concepto": "Horas extra", "cantidad": "3.00", "monto": "21.25",
    "quincena_origen": null,                // en un ajuste: etiqueta de la quincena original
    "detalle": null,                        // bonos: [{"concepto","monto"}]; decimo: [{"quincena","monto","estimado"}]
    "origenes": { "cantidad_registros": 1, "registros": [{ "tipo_registro": "tramo_horas_extra", "registro_id": 5, "fecha": "2026-10-05", "con_efecto": true }] }
  }],                                       // tipo_registro: solicitud|incidencia|tramo_horas_extra
  "bonos": [{ "id": 3, "concepto": "Productividad", "monto": "50.00" }],
  "total_ingresos": "…", "total_descuentos": "…", "base_gravable": "…", "css": "…", "seguro_educativo": "…", "isr": "…", "neto": "…",
  "saldo_vacaciones": "12.50",              // null mientras está en borrador; se copia al cerrar
  "advertencias": []
}

// ConfiguracionPlanilla (parámetros)
{ "dias_por_mes": "30", "dias_por_quincena": "15", "porcentaje_css": "0.0975", "porcentaje_seguro_educativo": "0.0125",
  "meses_proyeccion_isr": "13", "quincenas_por_anio": "26",
  "tabla_isr": [{ "desde": "0", "hasta": "11000", "base": "0", "porcentaje": "0" }, { "desde": "11000", "hasta": "50000", "base": "0", "porcentaje": "0.15" }, { "desde": "50000", "hasta": null, "base": "5850", "porcentaje": "0.25" }],
  "porcentaje_css_decimo": "0.0725", "porcentaje_seguro_educativo_decimo": "0", "porcentaje_isr_decimo": "0",
  "empresa_nombre": "Gestio Libre S.A.", "empresa_ruc": "" }
// dias_por_mes/dias_por_quincena se reemplazan por persona según su horario (22/11 o 26/13): la pantalla de parámetros NO los muestra.
// Los porcentajes son fracciones (0.0975 = 9.75 %); la pantalla muestra y pide porcentaje y convierte.
```

## Rutas

| Método y ruta | Quién | Cuerpo | Respuesta | Errores | Estado |
|---|---|---|---|---|---|
| `GET /api/planillas?tipo=quincena\|decimo` | RRHH | — | `[PlanillaResumen]` recientes primero | 403 | [hecha] |
| `POST /api/planillas/quincenas` | RRHH | `{anio, mes, mitad:"primera"\|"segunda"}` | 201 `PlanillaDetalle` | 400 `quincena_futura`; 409 `ya_hay_borrador`, `no_es_la_siguiente`, `ya_existe` | [hecha] |
| `GET /api/planillas/{id}` | RRHH | — | `PlanillaDetalle` | 404 | [hecha] |
| `POST /api/planillas/{id}/recalcular` | RRHH | — | `PlanillaDetalle` | 409 `planilla_cerrada` | [hecha; el 409 en T3] |
| `GET /api/planillas/{id}/recibos/{persona_id}` | RRHH | — | `Recibo` | 404 | [hecha] |
| `POST /api/planillas/{id}/bonos` | RRHH | `{persona_id, concepto, monto}` | 201 `Recibo` de esa persona (ya recalculado) | 400 `monto_invalido`, `concepto_invalido`; 404; 409 `planilla_cerrada`, `no_admite_bonos` (XIII) | [pendiente T3] |
| `PUT /api/planillas/{id}/bonos/{bono_id}` | RRHH | `{concepto, monto}` | 200 `Recibo` | igual | [pendiente T3] |
| `DELETE /api/planillas/{id}/bonos/{bono_id}` | RRHH | — | 200 `Recibo` | 404; 409 `planilla_cerrada` | [pendiente T3] |
| `POST /api/planillas/{id}/cerrar` | RRHH | — | 200 `PlanillaDetalle` (estado `cerrada`) | 409 `aun_no_se_puede_cerrar`, `planilla_cerrada`, `quincenas_sin_cerrar` (XIII), `faltan_datos` con `"detalle": {"sin_salario":[PersonaResumen], "sin_departamento":[PersonaResumen], "con_bonos_sin_recibo":[PersonaResumen]}` | [hecha] |
| `GET /api/catalogos/planilla` | RRHH | — | `ConfiguracionPlanilla` | 403 | [pendiente T3] |
| `PUT /api/catalogos/planilla` | RRHH | `ConfiguracionPlanilla` | 200 `ConfiguracionPlanilla` | 400 `configuracion_invalida` | [pendiente T3] |
| `POST /api/planillas/decimo` | RRHH | `{anio, partida: 1\|2\|3}` | 201 `PlanillaDetalle` (tipo `decimo`) | 400 `partida_futura`, `partida_invalida`; 409 `ya_existe` | [pendiente T4] |
| `GET /api/recibos/mios` | colaborador, supervisor, RRHH | — | `[{ "id", "planilla": PlanillaResumen, "neto", "cerrada_en" }]` solo cerradas, recientes primero | 403 gerencia/admin | [pendiente T4] |
| `GET /api/recibos/{id}` | dueño | — | `Recibo` | 404 si no es propio o no está cerrada | [pendiente T4] |

En el XIII, la tabla usa `conceptos.decimo` (monto ÷ 12), `css`, `isr`, `neto`; la cantidad de quincenas y cuántas son estimadas sale del `detalle` de la línea `decimo` en el `Recibo`.

## Textos fijos de la interfaz (Web los usa tal cual; QA los busca por rol y texto)

- Menú: desplegable **Planilla** con *Planilla quincenal* (solo RRHH, ruta `/planilla`) y *Mis recibos* (colaborador, supervisor, RRHH, ruta `/recibos`).
- Pantalla Planilla: título **"Planilla"**; pestañas **"Quincenas"** y **"XIII mes"**; selectores de año, mes y mitad (*Primera quincena* / *Segunda quincena*) o de partida (*1.ª partida*, *2.ª partida*, *3.ª partida*); botones **"Generar"**, **"Recalcular"**, **"Cerrar quincena"** (en XIII: **"Cerrar partida"**), **"Descargar CSV"**; chip de estado **"Borrador"** / **"Cerrada"**; tarjetas **"Ingresos"**, **"Descuentos"**, **"Deducciones de ley"**, **"Neto"**; buscador con la etiqueta **"Buscar por nombre o departamento"**.
- Detalle de una persona: botones **"Agregar bono"**, **"Editar"**, **"Quitar"**; diálogo de bono con campos **"Concepto"** y **"Monto"** y botón **"Guardar"**; cada línea con origen muestra **"N registros"** (desplegable).
- Diálogo de cierre: **"¿Cerrar la quincena 1–15 oct 2026?"** con botones **"Cancelar"** y **"Cerrar"**; si falta algo, lista **"Falta salario"** / **"Falta departamento"**.
- Mis recibos: título **"Mis recibos"**; cada fila con la etiqueta y el neto; botón **"Ver"**; en el recibo, botón **"Descargar PDF"**.
- Catálogos: sección **"Parámetros de planilla"** con botón **"Guardar parámetros"**.
- Archivos: `planilla-<inicio>.csv` (ej. `planilla-2026-10-01.csv`), en el XIII `planilla-xiii-<inicio>.csv`, y `recibo-<inicio>-<cedula>.pdf`.

### Precisiones (2026-12-04, pedidas por QA)
- Selectores de periodo: desplegables con etiqueta **"Año"**, **"Mes"**, **"Quincena"** (opciones *Primera quincena* / *Segunda quincena*) y, en la pestaña XIII, **"Partida"**. Los meses se muestran con su nombre (*Octubre*).
- El detalle de una persona se abre con **clic en su fila** de la tabla.
- Los diálogos son `AlertDialog` de Material.
- El CSV **no** trae los conceptos de los bonos (solo su total en la columna *Bonos*). La protección contra fórmulas se prueba con texto que sí sale en el CSV: nombre o departamento.
- Se puede generar cualquier quincena pasada como la primera (no hace falta septiembre para generar octubre).
- Gerencia y Admin reciben 403 en `/api/planillas*`; Admin y Gerencia reciben 403 en `/api/recibos/mios`.
- Un registro **con goce** (vacaciones o permiso con goce) aprobado tarde produce una línea `ajuste` con monto `"0.00"` y concepto terminado en "(sin efecto en el pago)"; por eso `conceptos.ajuste` puede valer `"0.00"` (también en el CSV).
- La línea `salario_ordinario` puede traer orígenes (permisos con goce de la quincena, todos con `con_efecto: false`), así que también muestra "N registros".
- Un borrador o cierre de `decimo` antes de la tarea 4 responde 409 `tipo_no_soportado` (desaparece con la tarea 4).

### Precisiones (2026-12-04, revisión final; reglas de Gabriel)
- **Horas extra y descuentos nunca se compensan**: las horas extra se pagan completas como ingreso y la tardanza/ausencia se descuenta aparte. Por eso los ajustes de quincena anterior tampoco se netean: `conceptos` trae dos claves, `ajuste_ingreso` y `ajuste_descuento`, ambas positivas (la clase de la línea en el `Recibo` sigue siendo `ajuste` y el signo va en `tipo`). En la tabla y el CSV son dos columnas: **"Ajustes a favor"** (en ingresos) y **"Ajustes en contra"** (en descuentos). Un ajuste con goce de `"0.00"` cuenta en `ajuste_ingreso`.
- **Todo número sale con 2 decimales**: montos, `cantidad` de las líneas (días `"11.00"`, horas `"3.00"`, minutos), `dias_pagables` (`"11.00"`), `saldo_vacaciones` (`"12.50"`), la `cantidad` de la línea `decimo` (total devengado, `"3520.00"`) y los `monto` de su `detalle`. Los porcentajes de `ConfiguracionPlanilla` siguen como fracción sin cambio.
- El diálogo de cierre, si falta algo, lista también **"Bono sin recibo"** (`con_bonos_sin_recibo`).
