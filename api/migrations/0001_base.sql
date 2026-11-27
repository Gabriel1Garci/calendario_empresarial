-- Migración base: usuarios, sesiones y auditoría inmutable. Fechas en UTC.

-- Personas que usan el sistema. departamento_id no tiene FK todavía: la agrega la rebanada 1.
CREATE TABLE usuarios (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nombre VARCHAR(80) NOT NULL,
    apellido VARCHAR(80) NOT NULL,
    cedula VARCHAR(20) NOT NULL UNIQUE,
    correo VARCHAR(160) NOT NULL UNIQUE,
    rol ENUM('colaborador','supervisor','rrhh','gerencia','admin') NOT NULL,
    departamento_id BIGINT UNSIGNED NULL,
    fecha_ingreso DATE NULL,
    salario_mensual DECIMAL(12,2) NULL,
    hash_contrasena VARCHAR(255) NOT NULL,
    debe_cambiar_contrasena BOOL NOT NULL DEFAULT TRUE,
    intentos_fallidos INT NOT NULL DEFAULT 0,
    bloqueado BOOL NOT NULL DEFAULT FALSE,
    activo BOOL NOT NULL DEFAULT TRUE,
    creado_en DATETIME(3) NOT NULL,
    actualizado_en DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Sesiones activas; solo se guarda el hash del token (SHA-256 en hex).
CREATE TABLE sesiones (
    hash_token CHAR(64) NOT NULL PRIMARY KEY,
    usuario_id BIGINT UNSIGNED NOT NULL,
    creada_en DATETIME(3) NOT NULL,
    ultima_actividad DATETIME(3) NOT NULL,
    INDEX idx_sesiones_usuario (usuario_id),
    CONSTRAINT fk_sesiones_usuario FOREIGN KEY (usuario_id) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Bitácora de eventos. usuario_id NULL = sistema o login fallido de un correo inexistente.
CREATE TABLE auditoria (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    usuario_id BIGINT UNSIGNED NULL,
    en_nombre_de BIGINT UNSIGNED NULL,
    accion VARCHAR(64) NOT NULL,
    entidad VARCHAR(64) NOT NULL,
    entidad_id VARCHAR(64) NULL,
    valor_anterior JSON NULL,
    valor_nuevo JSON NULL,
    ip VARCHAR(45) NULL,
    creado_en DATETIME(3) NOT NULL,
    INDEX idx_auditoria_usuario_fecha (usuario_id, creado_en),
    INDEX idx_auditoria_entidad (entidad, entidad_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- La auditoría es inmutable: se rechaza cualquier UPDATE o DELETE.
CREATE TRIGGER auditoria_sin_update BEFORE UPDATE ON auditoria FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'La auditoría no se puede modificar';

CREATE TRIGGER auditoria_sin_delete BEFORE DELETE ON auditoria FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'La auditoría no se puede modificar';
