# Nombre de la empresa en la barra, el inicio de sesión y la pestaña

Estado: **Aprobado** por Gabriel (2026-12-05). Cambio pequeño, pedido al ver la barra superior con el texto fijo *Gestio Libre*.

## Por qué

RRHH ya guarda el nombre de la empresa en *Catálogos → Parámetros de planilla* (sale en el recibo PDF), pero la app muestra
siempre *Gestio Libre*. Gabriel quiere que la app se vea como de esa empresa.

## Qué se hace (opción B, elegida por Gabriel)

- **Dónde sale el nombre:** barra superior (al lado del logo, en lugar de *Gestio Libre*), pantalla de inicio de sesión (debajo del
  logo) y título de la pestaña del navegador.
- **El logo no cambia:** sigue siendo el de Gestio Libre (marca del sistema).
- **API:** `GET /api/empresa` → `200 {"nombre": "<empresa_nombre>"}`, **sin sesión** (la pantalla de inicio lo necesita antes de
  entrar). Lee `empresa_nombre` de los parámetros de planilla (mismo dato del recibo). No expone el RUC ni otros parámetros.
  El nombre viaja recortado de espacios; puede llegar vacío.
- **Web:** un solo proveedor carga el nombre; si falla o llega vacío se muestra *Gestio Libre*. Cuando RRHH guarda los
  parámetros de planilla, el proveedor se refresca y la barra y la pestaña cambian al instante.
- Nombre largo en la barra: se corta con "…". En pantallas angostas la barra sigue mostrando solo el logo, como hoy.
- Mientras RRHH no lo cambie se verá *Gestio Libre S.A.* (el valor de fábrica). Al abrir la app, la pestaña dice *Gestio Libre*
  (el `<title>` de `index.html`) un instante antes de cargar el nombre.

## Enfoques considerados

- **Pedido público propio `GET /api/empresa`** (elegido): sirve también antes de iniciar sesión; un solo dato, un solo lugar.
- Mandar el nombre con los datos de la sesión: no sirve para la pantalla de inicio (aún no hay sesión).
- Guardar el nombre aparte de los parámetros de planilla: habría dos nombres que mantener iguales.

## Para quien construya

Nombres de archivos, proveedores y pruebas siguen el estilo de cada módulo. El texto de respaldo es exactamente `Gestio Libre`.
