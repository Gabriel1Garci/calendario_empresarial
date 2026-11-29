-- Migración 0004 (rebanada 3): ajustes manuales del saldo de vacaciones. El saldo no se guarda: se calcula
-- (días desde el ingreso / 11 − vacaciones aprobadas + ajustes). Fechas en UTC.

-- Cada ajuste suma (positivo) o resta (negativo) días al saldo de una persona; RRHH siempre indica el motivo.
CREATE TABLE ajustes_saldo (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    usuario_id BIGINT UNSIGNED NOT NULL,
    dias DECIMAL(6,2) NOT NULL,
    motivo VARCHAR(300) NOT NULL,
    registrado_por BIGINT UNSIGNED NOT NULL,
    creado_en DATETIME(3) NOT NULL,
    INDEX idx_ajustes_saldo_usuario_creado (usuario_id, creado_en),
    CONSTRAINT fk_ajustes_saldo_usuario FOREIGN KEY (usuario_id) REFERENCES usuarios (id),
    CONSTRAINT fk_ajustes_saldo_registrado_por FOREIGN KEY (registrado_por) REFERENCES usuarios (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Solo se agregan ajustes: un error se corrige con otro ajuste, así queda el historial completo.
CREATE TRIGGER ajustes_saldo_sin_update BEFORE UPDATE ON ajustes_saldo FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Los ajustes de saldo no se pueden modificar';

CREATE TRIGGER ajustes_saldo_sin_delete BEFORE DELETE ON ajustes_saldo FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Los ajustes de saldo no se pueden modificar';
