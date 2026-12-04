-- Migración 0006 (rebanada 6): planilla quincenal, décimo tercer mes, recibos con trazabilidad y bonos. Fechas en UTC
-- salvo `inicio` y `fin`, que son fechas de Panamá del período que se paga.

-- Una planilla por quincena (o por partida del XIII mes). Al cerrarla se copia la configuración que se usó.
CREATE TABLE planillas (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    tipo ENUM('quincena', 'decimo') NOT NULL,
    anio SMALLINT NOT NULL,
    mes TINYINT UNSIGNED NULL,
    mitad ENUM('primera', 'segunda') NULL,
    partida TINYINT UNSIGNED NULL,
    inicio DATE NOT NULL,
    fin DATE NOT NULL,
    estado ENUM('borrador', 'cerrada') NOT NULL,
    configuracion JSON NULL,
    generada_por BIGINT UNSIGNED NOT NULL,
    generada_en DATETIME(3) NOT NULL,
    recalculada_en DATETIME(3) NOT NULL,
    cerrada_por BIGINT UNSIGNED NULL,
    cerrada_en DATETIME(3) NULL,
    UNIQUE KEY uq_planillas_tipo_inicio (tipo, inicio),
    CONSTRAINT fk_planillas_generada_por FOREIGN KEY (generada_por) REFERENCES usuarios (id),
    CONSTRAINT fk_planillas_cerrada_por FOREIGN KEY (cerrada_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Recibo de una persona en una planilla, con copia de sus datos al generar (nombre, cédula, departamento, salario).
CREATE TABLE recibos (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    planilla_id BIGINT UNSIGNED NOT NULL,
    persona_id BIGINT UNSIGNED NOT NULL,
    nombre_completo VARCHAR(170) NOT NULL,
    cedula VARCHAR(20) NOT NULL,
    departamento VARCHAR(100) NULL,
    fecha_ingreso DATE NULL,
    salario_mensual DECIMAL(12,2) NULL,
    tipo_jornada VARCHAR(30) NULL,
    dias_pagables DECIMAL(8,4) NOT NULL,
    total_ingresos DECIMAL(12,2) NOT NULL,
    total_descuentos DECIMAL(12,2) NOT NULL,
    base_gravable DECIMAL(12,2) NOT NULL,
    css DECIMAL(12,2) NOT NULL,
    seguro_educativo DECIMAL(12,2) NOT NULL,
    isr DECIMAL(12,2) NOT NULL,
    neto DECIMAL(12,2) NOT NULL,
    saldo_vacaciones DECIMAL(8,2) NULL,
    advertencias JSON NOT NULL,
    UNIQUE KEY uq_recibos_planilla_persona (planilla_id, persona_id),
    INDEX idx_recibos_persona (persona_id),
    CONSTRAINT fk_recibos_planilla FOREIGN KEY (planilla_id) REFERENCES planillas (id),
    CONSTRAINT fk_recibos_persona FOREIGN KEY (persona_id) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Líneas del recibo (ingresos, descuentos y deducciones), en el orden en que se muestran.
CREATE TABLE lineas_recibo (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    recibo_id BIGINT UNSIGNED NOT NULL,
    orden SMALLINT UNSIGNED NOT NULL,
    clase VARCHAR(30) NOT NULL,
    tipo ENUM('ingreso', 'descuento', 'deduccion') NOT NULL,
    concepto VARCHAR(200) NOT NULL,
    cantidad DECIMAL(14,4) NULL,
    monto DECIMAL(12,2) NOT NULL,
    quincena_origen VARCHAR(20) NULL,
    detalle JSON NULL,
    INDEX idx_lineas_recibo_recibo (recibo_id, orden),
    CONSTRAINT fk_lineas_recibo_recibo FOREIGN KEY (recibo_id) REFERENCES recibos (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Registros (solicitud, incidencia o tramo de horas extra) que originaron una línea: la trazabilidad del recibo.
CREATE TABLE origenes_linea (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    linea_id BIGINT UNSIGNED NOT NULL,
    tipo_registro ENUM('solicitud', 'incidencia', 'tramo_horas_extra') NOT NULL,
    registro_id BIGINT UNSIGNED NOT NULL,
    fecha DATE NOT NULL,
    con_efecto BOOL NOT NULL,
    INDEX idx_origenes_linea_linea (linea_id),
    INDEX idx_origenes_linea_registro (tipo_registro, registro_id, fecha),
    CONSTRAINT fk_origenes_linea_linea FOREIGN KEY (linea_id) REFERENCES lineas_recibo (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Bonos que RRHH carga a una persona en el borrador de una planilla.
CREATE TABLE bonos (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    planilla_id BIGINT UNSIGNED NOT NULL,
    persona_id BIGINT UNSIGNED NOT NULL,
    concepto VARCHAR(100) NOT NULL,
    monto DECIMAL(12,2) NOT NULL,
    creado_por BIGINT UNSIGNED NOT NULL,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL,
    INDEX idx_bonos_planilla_persona (planilla_id, persona_id),
    CONSTRAINT fk_bonos_planilla FOREIGN KEY (planilla_id) REFERENCES planillas (id),
    CONSTRAINT fk_bonos_persona FOREIGN KEY (persona_id) REFERENCES usuarios (id),
    CONSTRAINT fk_bonos_creado_por FOREIGN KEY (creado_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
