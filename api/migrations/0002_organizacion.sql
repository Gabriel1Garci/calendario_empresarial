-- Migración 0002 (rebanada 1): departamentos, horarios base, feriados, catálogos y configuración. Fechas en UTC.

-- Departamentos con su supervisor (uno por departamento) y los cupos de ausencia simultánea.
CREATE TABLE departamentos (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nombre VARCHAR(80) NOT NULL UNIQUE,
    supervisor_id BIGINT UNSIGNED NULL UNIQUE,
    limite_por_dia INT UNSIGNED NOT NULL DEFAULT 1,
    limite_por_hora INT UNSIGNED NOT NULL DEFAULT 1,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL,
    CONSTRAINT fk_departamentos_supervisor FOREIGN KEY (supervisor_id) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Historial de horarios de cada departamento; cada fila rige desde `vigente_desde`.
CREATE TABLE horarios_base (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    departamento_id BIGINT UNSIGNED NOT NULL,
    vigente_desde DATE NOT NULL,
    dias_laborables VARCHAR(27) NOT NULL,
    hora_entrada TIME NOT NULL,
    hora_salida TIME NOT NULL,
    almuerzo_minutos SMALLINT UNSIGNED NOT NULL DEFAULT 60,
    creado_en DATETIME(3) NOT NULL,
    UNIQUE KEY uq_horarios_departamento_vigencia (departamento_id, vigente_desde),
    CONSTRAINT fk_horarios_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Días feriados nacionales (precargados y los que agregue RRHH).
CREATE TABLE feriados (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    fecha DATE NOT NULL UNIQUE,
    nombre VARCHAR(80) NOT NULL,
    activo BOOL NOT NULL DEFAULT TRUE,
    precargado BOOL NOT NULL DEFAULT FALSE,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Catálogo de tipos de permiso y si por defecto son con goce de salario.
CREATE TABLE tipos_permiso (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nombre VARCHAR(80) NOT NULL UNIQUE,
    con_goce_por_defecto BOOL NOT NULL,
    activo BOOL NOT NULL DEFAULT TRUE,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Catálogo de motivos que se pueden elegir al reportar una incidencia.
CREATE TABLE motivos_incidencia (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nombre VARCHAR(80) NOT NULL UNIQUE,
    activo BOOL NOT NULL DEFAULT TRUE,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Parámetros del sistema en formato clave/valor JSON.
CREATE TABLE configuracion (
    clave VARCHAR(64) NOT NULL PRIMARY KEY,
    valor JSON NOT NULL,
    actualizado_en DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Ahora sí: el departamento de un usuario debe existir.
ALTER TABLE usuarios
    ADD CONSTRAINT fk_usuarios_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id);

-- Precarga: departamento de Recursos Humanos con su horario de oficina.
INSERT INTO departamentos (nombre, limite_por_dia, limite_por_hora, creado_en, actualizado_en)
VALUES ('Recursos Humanos', 1, 1, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3));

INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, almuerzo_minutos, creado_en)
SELECT id, '2026-01-01', 'lun,mar,mie,jue,vie', '08:00:00', '17:00:00', 60, UTC_TIMESTAMP(3)
FROM departamentos WHERE nombre = 'Recursos Humanos';

-- Los usuarios de RRHH que ya existían quedan en ese departamento.
UPDATE usuarios SET departamento_id = (SELECT id FROM departamentos WHERE nombre = 'Recursos Humanos')
WHERE rol = 'rrhh' AND departamento_id IS NULL;

-- Precarga: feriados nacionales de Panamá de 2026 y 2027.
INSERT INTO feriados (fecha, nombre, precargado, creado_en, actualizado_en)
SELECT CONCAT(anio.valor, f.mes_dia), f.nombre, TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)
FROM (SELECT 2026 AS valor UNION ALL SELECT 2027) AS anio
CROSS JOIN (
    SELECT '-01-01' AS mes_dia, 'Año Nuevo' AS nombre
    UNION ALL SELECT '-01-09', 'Día de los Mártires'
    UNION ALL SELECT '-05-01', 'Día del Trabajo'
    UNION ALL SELECT '-11-03', 'Separación de Panamá de Colombia'
    UNION ALL SELECT '-11-05', 'Consolidación de la Separación (Colón)'
    UNION ALL SELECT '-11-10', 'Primer Grito de Independencia'
    UNION ALL SELECT '-11-28', 'Independencia de Panamá de España'
    UNION ALL SELECT '-12-08', 'Día de las Madres'
    UNION ALL SELECT '-12-20', 'Día de Duelo Nacional'
    UNION ALL SELECT '-12-25', 'Navidad'
) AS f;

-- Precarga: tipos de permiso y motivos de incidencia.
INSERT INTO tipos_permiso (nombre, con_goce_por_defecto, creado_en, actualizado_en) VALUES
    ('Cita médica', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Matrimonio', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Duelo', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Cumpleaños', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Maternidad', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Incapacidad CSS', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Trámite personal', FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3));

INSERT INTO motivos_incidencia (nombre, creado_en, actualizado_en) VALUES
    ('Enfermedad', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Cita médica', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Emergencia familiar', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Problema de transporte', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)),
    ('Trámite personal', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3));
