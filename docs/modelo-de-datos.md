# Modelo de datos — Gestio Libre

Base de datos **MariaDB 11.4** (motor InnoDB, `utf8mb4`). El esquema sale de las migraciones versionadas de
[`api/migrations/`](../api/migrations/) (0001 a 0007), que la API aplica al arrancar con SQLx.

Son **21 tablas** en cuatro grupos. Los diagramas se dibujan con Mermaid (GitHub los muestra solos).

## 1. Vista general

Cada caja es una tabla; las líneas son llaves foráneas. Casi todo cuelga de `usuarios` y de `departamentos`.

```mermaid
erDiagram
    departamentos ||--o{ usuarios : "agrupa"
    usuarios |o--o| departamentos : "supervisa"
    departamentos ||--o{ horarios_base : "tiene"
    usuarios ||--o{ sesiones : "abre"
    usuarios ||--o{ ajustes_saldo : "recibe"
    usuarios ||--o{ solicitudes : "pide"
    tipos_permiso |o--o{ solicitudes : "clasifica"
    solicitudes ||--o{ cupos_solicitud : "ocupa"
    usuarios ||--o{ incidencias : "tiene"
    motivos_incidencia |o--o{ incidencias : "explica"
    incidencias ||--o{ dias_incidencia : "cubre"
    usuarios ||--o{ horas_extra : "trabaja"
    horas_extra ||--o{ tramos_horas_extra : "se divide en"
    planillas ||--o{ recibos : "contiene"
    usuarios ||--o{ recibos : "cobra"
    recibos ||--o{ lineas_recibo : "detalla"
    lineas_recibo ||--o{ origenes_linea : "se rastrea a"
    planillas ||--o{ bonos : "incluye"
    usuarios ||--o{ bonos : "recibe"
    usuarios |o..o{ auditoria : "hace (sin FK)"
```

Tablas sin relaciones: `feriados`, `configuracion` (parámetros de planilla y nombre de la empresa).

## 2. Personas, organización y seguridad

```mermaid
erDiagram
    usuarios {
        bigint id PK
        varchar nombre
        varchar apellido
        varchar cedula UK
        varchar correo UK
        enum rol "colaborador, supervisor, rrhh, gerencia, admin"
        bigint departamento_id FK
        date fecha_ingreso "base del saldo de vacaciones"
        decimal salario_mensual
        varchar hash_contrasena "argon2"
        bool debe_cambiar_contrasena
        int intentos_fallidos
        bool bloqueado
        bool activo
    }
    departamentos {
        bigint id PK
        varchar nombre UK
        bigint supervisor_id FK,UK "un supervisor por departamento"
        int limite_por_dia "personas fuera por día"
        int limite_por_hora "personas fuera por franja"
    }
    horarios_base {
        bigint id PK
        bigint departamento_id FK
        date vigente_desde "UK con departamento_id"
        varchar dias_laborables
        time hora_entrada
        time hora_salida
        smallint almuerzo_minutos
    }
    sesiones {
        char hash_token PK "solo el hash; el token va en una cookie"
        bigint usuario_id FK
        datetime creada_en
        datetime ultima_actividad
    }
    auditoria {
        bigint id PK
        bigint usuario_id "quién lo hizo"
        bigint en_nombre_de "a nombre de quién"
        varchar accion
        varchar entidad
        varchar entidad_id
        json valor_anterior
        json valor_nuevo
        varchar ip
        datetime creado_en
    }
    feriados {
        bigint id PK
        date fecha UK
        varchar nombre
        bool activo
        bool precargado
        bool recurrente "se repite cada año"
    }
    tipos_permiso {
        bigint id PK
        varchar nombre UK
        bool con_goce_por_defecto
        bool activo
    }
    motivos_incidencia {
        bigint id PK
        varchar nombre UK
        bool activo
    }
    configuracion {
        varchar clave PK
        json valor
    }
    ajustes_saldo {
        bigint id PK
        bigint usuario_id FK
        decimal dias "positivo o negativo"
        varchar motivo
        bigint registrado_por FK
    }

    departamentos ||--o{ usuarios : "agrupa"
    usuarios |o--o| departamentos : "supervisa"
    departamentos ||--o{ horarios_base : "tiene"
    usuarios ||--o{ sesiones : "abre"
    usuarios ||--o{ ajustes_saldo : "recibe"
    usuarios ||--o{ ajustes_saldo : "registra"
```

## 3. Solicitudes, ausencias, tardanzas y horas extra

```mermaid
erDiagram
    solicitudes {
        bigint id PK
        bigint solicitante_id FK
        bigint departamento_id FK "copia al pedir"
        enum tipo "vacaciones, permiso_dia, permiso_horas"
        bigint tipo_permiso_id FK
        date fecha_inicio
        date fecha_fin
        time hora_inicio
        time hora_fin
        enum estado "pendiente_supervisor, pendiente_rrhh, aprobada, rechazada, devuelta, cancelada"
        bool con_goce
        varchar motivo_rechazo
        varchar mensaje_devolucion
        bigint decidida_supervisor_por FK
        bigint decidida_rrhh_por FK
        datetime enviada_en "orden de llegada"
    }
    cupos_solicitud {
        bigint id PK
        bigint solicitud_id FK
        date fecha
        time franja_inicio "NULL = día completo"
    }
    incidencias {
        bigint id PK
        bigint persona_id FK
        bigint departamento_id FK
        enum tipo "ausencia, tardanza"
        date fecha_inicio
        date fecha_fin
        time hora_llegada
        smallint minutos
        bigint motivo_id FK
        enum estado "registrada, justificada, injustificada"
        bigint registrada_por FK
        bigint decidida_por FK
    }
    dias_incidencia {
        bigint id PK
        bigint incidencia_id FK
        bigint persona_id FK "UK con fecha"
        date fecha
    }
    horas_extra {
        bigint id PK
        bigint persona_id FK
        bigint departamento_id FK
        datetime inicio
        datetime fin "puede cruzar medianoche"
        enum estado "pendiente_supervisor, pendiente_rrhh, confirmada, rechazada"
        bigint decidida_supervisor_por FK
        bigint decidida_rrhh_por FK
    }
    tramos_horas_extra {
        bigint id PK
        bigint horas_extra_id FK
        date fecha
        decimal horas
        enum periodo "diurno, nocturno"
        enum tipo_dia "laborable, descanso, feriado"
        decimal factor_art33
        decimal recargo_dia
        bool excede_tope "art. 36"
        decimal factor_total
    }
    tipos_permiso {
        bigint id PK
    }
    motivos_incidencia {
        bigint id PK
    }
    usuarios {
        bigint id PK
    }

    usuarios ||--o{ solicitudes : "pide"
    tipos_permiso |o--o{ solicitudes : "clasifica"
    solicitudes ||--o{ cupos_solicitud : "ocupa"
    usuarios ||--o{ incidencias : "tiene"
    motivos_incidencia |o--o{ incidencias : "explica"
    incidencias ||--o{ dias_incidencia : "cubre"
    usuarios ||--o{ horas_extra : "trabaja"
    horas_extra ||--o{ tramos_horas_extra : "se divide en"
```

## 4. Planilla quincenal, XIII mes y recibos

```mermaid
erDiagram
    planillas {
        bigint id PK
        enum tipo "quincena, decimo"
        smallint anio
        tinyint mes
        enum mitad "primera, segunda"
        tinyint partida "XIII: 1, 2 o 3"
        date inicio "UK con tipo"
        date fin
        enum estado "borrador, cerrada"
        json configuracion "parámetros congelados al cerrar"
        bigint generada_por FK
        bigint cerrada_por FK
    }
    recibos {
        bigint id PK
        bigint planilla_id FK "UK con persona_id"
        bigint persona_id FK
        varchar nombre_completo "copia al cerrar"
        varchar cedula
        decimal salario_mensual
        decimal total_ingresos
        decimal total_descuentos
        decimal css
        decimal seguro_educativo
        decimal isr
        decimal neto
        json advertencias
    }
    lineas_recibo {
        bigint id PK
        bigint recibo_id FK
        smallint orden
        enum tipo "ingreso, descuento, deduccion"
        varchar concepto
        decimal cantidad
        decimal monto
        varchar quincena_origen "ajustes tardíos"
    }
    origenes_linea {
        bigint id PK
        bigint linea_id FK
        enum tipo_registro "solicitud, incidencia, tramo_horas_extra"
        bigint registro_id
        date fecha
        bool con_efecto
    }
    bonos {
        bigint id PK
        bigint planilla_id FK
        bigint persona_id FK
        varchar concepto
        decimal monto
        bigint creado_por FK
    }
    usuarios {
        bigint id PK
    }

    planillas ||--o{ recibos : "contiene"
    usuarios ||--o{ recibos : "cobra"
    recibos ||--o{ lineas_recibo : "detalla"
    lineas_recibo ||--o{ origenes_linea : "se rastrea a"
    planillas ||--o{ bonos : "incluye"
    usuarios ||--o{ bonos : "recibe"
```

`origenes_linea` es lo que permite explicar cada cifra del recibo: cada línea apunta a los registros aprobados
(solicitud, ausencia o tardanza, tramo de horas extra) que la originaron.

## 5. Qué guarda cada tabla

| Tabla | Migración | Qué guarda |
|---|---|---|
| `usuarios` | 0001 | Personas con su rol, departamento, fecha de ingreso, salario y estado de la cuenta |
| `sesiones` | 0001 | Sesiones abiertas; solo se guarda el hash del token |
| `auditoria` | 0001 | Cada acción importante, con el valor anterior y el nuevo |
| `departamentos` | 0002 | Departamentos, su supervisor y los dos límites de personas fuera |
| `horarios_base` | 0002 | Horario de cada departamento con fecha de vigencia (el viejo se conserva) |
| `feriados` | 0002, 0007 | Feriados de Panamá precargados y los que agrega RRHH; `recurrente` se repite cada año |
| `tipos_permiso` | 0002 | Catálogo de permisos (con o sin goce por defecto) |
| `motivos_incidencia` | 0002 | Catálogo de motivos de ausencia y tardanza |
| `configuracion` | 0002 | Parámetros clave → JSON: recargos, CSS, seguro educativo, ISR, XIII mes, nombre de la empresa |
| `solicitudes` | 0003 | Vacaciones y permisos con su estado en el flujo supervisor → RRHH |
| `cupos_solicitud` | 0003 | Cada día (o franja de un día) que ocupa una solicitud; con esto se cuentan los cupos |
| `ajustes_saldo` | 0004 | Ajustes manuales del saldo de vacaciones con su motivo |
| `incidencias` | 0005 | Ausencias y tardanzas y su validación por RRHH |
| `dias_incidencia` | 0005 | Un día por fila; impide registrar dos ausencias de la misma persona el mismo día |
| `horas_extra` | 0005 | Horas extra con su flujo supervisor → RRHH |
| `tramos_horas_extra` | 0005 | El cálculo de cada registro partido en tramos (diurno/nocturno, tipo de día, recargos) |
| `planillas` | 0006 | Quincenas y partidas del XIII mes, en borrador o cerradas |
| `recibos` | 0006 | El recibo de cada persona en cada planilla, con totales y deducciones |
| `lineas_recibo` | 0006 | Las líneas del recibo (salario, horas extra, descuentos, bonos, ajustes) |
| `origenes_linea` | 0006 | De qué registros sale cada línea |
| `bonos` | 0006 | Bonos que RRHH agrega a una quincena en borrador |

## 6. Reglas que cuida la base de datos

- **Auditoría inmutable:** los triggers `auditoria_sin_update` y `auditoria_sin_delete` rechazan cualquier `UPDATE`
  o `DELETE`. Los ajustes de saldo están protegidos igual (`ajustes_saldo_sin_update`, `ajustes_saldo_sin_delete`).
  `auditoria.usuario_id` no tiene llave foránea y queda en NULL cuando el evento es del sistema o es un inicio de
  sesión fallido con un correo que no existe.
- **Saldo de vacaciones calculado, nunca guardado:** sale de `usuarios.fecha_ingreso`, las solicitudes aprobadas y
  `ajustes_saldo`. Así, cancelar una vacación devuelve los días sin tocar nada más.
- **Un solo supervisor por departamento:** `departamentos.supervisor_id` es `UNIQUE`.
- **Sin días repetidos:** `dias_incidencia` tiene `UNIQUE (persona_id, fecha)`; `horarios_base`, `UNIQUE (departamento_id, vigente_desde)`.
- **Una planilla por periodo y un recibo por persona:** `UNIQUE (tipo, inicio)` en `planillas` y
  `UNIQUE (planilla_id, persona_id)` en `recibos`.
- **Planilla cerrada = congelada:** al cerrar, el recibo copia nombre, cédula, salario y los parámetros vigentes
  (`planillas.configuracion`), para que el PDF salga igual aunque después cambien los datos.
- **Sin interbloqueos:** las transacciones bloquean siempre en el mismo orden: usuarios (id ascendente) →
  departamento → solicitudes.
