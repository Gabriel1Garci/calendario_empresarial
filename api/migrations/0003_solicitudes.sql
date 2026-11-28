-- Migración 0003 (rebanada 2): solicitudes de vacaciones y permisos, y las unidades de cupo que ocupan. Fechas en UTC.

-- Cada solicitud guarda el departamento con el que se envió (cada envío cuenta para el cupo de ese departamento).
CREATE TABLE solicitudes (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    solicitante_id BIGINT UNSIGNED NOT NULL,
    departamento_id BIGINT UNSIGNED NOT NULL,
    tipo ENUM('vacaciones', 'permiso_dia', 'permiso_horas') NOT NULL,
    tipo_permiso_id BIGINT UNSIGNED NULL,
    fecha_inicio DATE NOT NULL,
    fecha_fin DATE NOT NULL,
    hora_inicio TIME NULL,
    hora_fin TIME NULL,
    comentario VARCHAR(300) NULL,
    estado ENUM('pendiente_supervisor', 'pendiente_rrhh', 'aprobada', 'rechazada', 'devuelta', 'cancelada') NOT NULL,
    con_goce BOOL NULL,
    motivo_rechazo VARCHAR(300) NULL,
    mensaje_devolucion VARCHAR(300) NULL,
    decidida_supervisor_por BIGINT UNSIGNED NULL,
    decidida_rrhh_por BIGINT UNSIGNED NULL,
    enviada_en DATETIME(3) NOT NULL,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL,
    INDEX idx_solicitudes_departamento_estado (departamento_id, estado),
    INDEX idx_solicitudes_solicitante_estado_inicio (solicitante_id, estado, fecha_inicio),
    CONSTRAINT fk_solicitudes_solicitante FOREIGN KEY (solicitante_id) REFERENCES usuarios (id),
    CONSTRAINT fk_solicitudes_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id),
    CONSTRAINT fk_solicitudes_tipo_permiso FOREIGN KEY (tipo_permiso_id) REFERENCES tipos_permiso (id),
    CONSTRAINT fk_solicitudes_supervisor FOREIGN KEY (decidida_supervisor_por) REFERENCES usuarios (id),
    CONSTRAINT fk_solicitudes_rrhh FOREIGN KEY (decidida_rrhh_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Unidades de cupo que ocupa una solicitud: un día completo (`franja_inicio` NULL) o una franja de 30 minutos.
CREATE TABLE cupos_solicitud (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    solicitud_id BIGINT UNSIGNED NOT NULL,
    fecha DATE NOT NULL,
    franja_inicio TIME NULL,
    INDEX idx_cupos_fecha_franja (fecha, franja_inicio),
    INDEX idx_cupos_solicitud (solicitud_id),
    CONSTRAINT fk_cupos_solicitud FOREIGN KEY (solicitud_id) REFERENCES solicitudes (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
