-- Migración 0005 (rebanada 5): ausencias, tardanzas y horas extra. Fechas en UTC salvo las horas de
-- `horas_extra` y `tramos_horas_extra`, que son hora local de Panamá (UTC-5).

-- Ausencias (uno o más días) y tardanzas (un día) que RRHH valida. Guarda el departamento en el que ocurrieron.
CREATE TABLE incidencias (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    persona_id BIGINT UNSIGNED NOT NULL,
    departamento_id BIGINT UNSIGNED NOT NULL,
    tipo ENUM('ausencia', 'tardanza') NOT NULL,
    fecha_inicio DATE NOT NULL,
    fecha_fin DATE NOT NULL,
    hora_inicio TIME NULL,
    hora_llegada TIME NULL,
    minutos SMALLINT UNSIGNED NULL,
    motivo_id BIGINT UNSIGNED NULL,
    motivo_otro VARCHAR(300) NULL,
    comentario VARCHAR(300) NULL,
    estado ENUM('registrada', 'justificada', 'injustificada') NOT NULL,
    registrada_por BIGINT UNSIGNED NOT NULL,
    decidida_por BIGINT UNSIGNED NULL,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL,
    INDEX idx_incidencias_persona_estado (persona_id, estado),
    INDEX idx_incidencias_departamento_estado (departamento_id, estado),
    CONSTRAINT fk_incidencias_persona FOREIGN KEY (persona_id) REFERENCES usuarios (id),
    CONSTRAINT fk_incidencias_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id),
    CONSTRAINT fk_incidencias_motivo FOREIGN KEY (motivo_id) REFERENCES motivos_incidencia (id),
    CONSTRAINT fk_incidencias_registrada_por FOREIGN KEY (registrada_por) REFERENCES usuarios (id),
    CONSTRAINT fk_incidencias_decidida_por FOREIGN KEY (decidida_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Un día por fila: la base de datos impide dos incidencias de la misma persona el mismo día.
CREATE TABLE dias_incidencia (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    incidencia_id BIGINT UNSIGNED NOT NULL,
    persona_id BIGINT UNSIGNED NOT NULL,
    fecha DATE NOT NULL,
    UNIQUE KEY uq_dias_incidencia_persona_fecha (persona_id, fecha),
    INDEX idx_dias_incidencia_incidencia (incidencia_id),
    CONSTRAINT fk_dias_incidencia_incidencia FOREIGN KEY (incidencia_id) REFERENCES incidencias (id),
    CONSTRAINT fk_dias_incidencia_persona FOREIGN KEY (persona_id) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Horas extra que registra la propia persona; las aprueba su supervisor y las confirma RRHH. `inicio` y `fin` son hora de Panamá.
CREATE TABLE horas_extra (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    persona_id BIGINT UNSIGNED NOT NULL,
    departamento_id BIGINT UNSIGNED NOT NULL,
    inicio DATETIME NOT NULL,
    fin DATETIME NOT NULL,
    comentario VARCHAR(300) NULL,
    estado ENUM('pendiente_supervisor', 'pendiente_rrhh', 'confirmada', 'rechazada') NOT NULL,
    motivo_rechazo VARCHAR(300) NULL,
    decidida_supervisor_por BIGINT UNSIGNED NULL,
    decidida_rrhh_por BIGINT UNSIGNED NULL,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL,
    INDEX idx_horas_extra_persona_estado (persona_id, estado),
    INDEX idx_horas_extra_departamento_estado (departamento_id, estado),
    CONSTRAINT fk_horas_extra_persona FOREIGN KEY (persona_id) REFERENCES usuarios (id),
    CONSTRAINT fk_horas_extra_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id),
    CONSTRAINT fk_horas_extra_supervisor FOREIGN KEY (decidida_supervisor_por) REFERENCES usuarios (id),
    CONSTRAINT fk_horas_extra_rrhh FOREIGN KEY (decidida_rrhh_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Desglose congelado al confirmar: horas y factores por tramo (día, período diurno o nocturno, tipo de día).
CREATE TABLE tramos_horas_extra (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    horas_extra_id BIGINT UNSIGNED NOT NULL,
    fecha DATE NOT NULL,
    inicio DATETIME NOT NULL,
    fin DATETIME NOT NULL,
    horas DECIMAL(14,10) NOT NULL,
    periodo ENUM('diurno', 'nocturno') NOT NULL,
    tipo_dia ENUM('laborable', 'descanso', 'feriado') NOT NULL,
    factor_art33 DECIMAL(8,4) NOT NULL,
    recargo_dia DECIMAL(8,4) NOT NULL,
    excede_tope BOOL NOT NULL,
    factor_total DECIMAL(16,8) NOT NULL,
    INDEX idx_tramos_horas_extra_registro (horas_extra_id),
    CONSTRAINT fk_tramos_horas_extra_registro FOREIGN KEY (horas_extra_id) REFERENCES horas_extra (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
