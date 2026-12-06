-- Feriados recurrentes: se repiten cada año desde el año de su fecha guardada, con el mismo día y mes.
ALTER TABLE feriados ADD COLUMN recurrente BOOL NOT NULL DEFAULT FALSE AFTER precargado;

-- Los precargados de 2026 pasan a ser recurrentes; las copias de 2027 con el mismo día y mes sobran.
UPDATE feriados SET recurrente = TRUE WHERE precargado AND YEAR(fecha) = 2026;

DELETE FROM feriados
WHERE precargado AND YEAR(fecha) = 2027
  AND DATE_FORMAT(fecha, '%m-%d') IN (
      SELECT DATE_FORMAT(fecha, '%m-%d') FROM (
          SELECT fecha FROM feriados WHERE precargado AND YEAR(fecha) = 2026
      ) AS de_2026
  );
