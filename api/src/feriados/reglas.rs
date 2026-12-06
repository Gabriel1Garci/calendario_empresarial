//! Patrón Funciones puras: reglas de fechas de los feriados (ocurrencias de un recurrente y choques), sin base de
//! datos, para probarlas aisladas.

use chrono::{Datelike, NaiveDate};

/// Fechas dentro de `desde..=hasta` en que ocurre un feriado.
/// Un feriado único ocurre solo en su fecha; uno recurrente, cada año desde el de su fecha guardada, en el mismo
/// día y mes.
pub fn ocurrencias_entre(
    fecha_guardada: NaiveDate,
    recurrente: bool,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Vec<NaiveDate> {
    if !recurrente {
        return if (desde..=hasta).contains(&fecha_guardada) { vec![fecha_guardada] } else { vec![] };
    }
    let primer_anio = desde.year().max(fecha_guardada.year());
    (primer_anio..=hasta.year())
        .filter_map(|anio| NaiveDate::from_ymd_opt(anio, fecha_guardada.month(), fecha_guardada.day()))
        .filter(|fecha| (desde..=hasta).contains(fecha))
        .collect()
}

/// Dos feriados (fecha guardada, recurrente) chocan si alguna fecha en que ocurre uno es una fecha en que ocurre
/// el otro.
pub fn chocan(a: (NaiveDate, bool), b: (NaiveDate, bool)) -> bool {
    let (fecha_a, recurrente_a) = a;
    let (fecha_b, recurrente_b) = b;
    let mismo_dia_y_mes = fecha_a.month() == fecha_b.month() && fecha_a.day() == fecha_b.day();
    match (recurrente_a, recurrente_b) {
        (false, false) => fecha_a == fecha_b,
        (true, true) => mismo_dia_y_mes,
        // El único debe caer en el año del recurrente o después.
        (true, false) => mismo_dia_y_mes && fecha_b.year() >= fecha_a.year(),
        (false, true) => mismo_dia_y_mes && fecha_a.year() >= fecha_b.year(),
    }
}

/// Primera fecha en que ocurren a la vez dos feriados que chocan (la fecha del existente que estorba).
/// Con un recurrente y un único es la del único; con dos recurrentes, la del más reciente de sus años.
pub fn fecha_del_choque(a: (NaiveDate, bool), b: (NaiveDate, bool)) -> Option<NaiveDate> {
    if !chocan(a, b) {
        return None;
    }
    let (fecha_a, recurrente_a) = a;
    let (fecha_b, recurrente_b) = b;
    match (recurrente_a, recurrente_b) {
        (true, true) => NaiveDate::from_ymd_opt(fecha_a.year().max(fecha_b.year()), fecha_a.month(), fecha_a.day()),
        (true, false) => Some(fecha_b),
        _ => Some(fecha_a),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    #[test]
    fn unico_ocurre_solo_en_su_fecha_si_esta_en_el_rango() {
        let f = fecha("2026-12-25");
        assert_eq!(ocurrencias_entre(f, false, fecha("2026-12-01"), fecha("2026-12-31")), vec![f]);
        assert!(ocurrencias_entre(f, false, fecha("2027-12-01"), fecha("2027-12-31")).is_empty());
    }

    #[test]
    fn recurrente_cruza_el_anio() {
        let navidad = fecha("2026-12-25");
        let anio_nuevo = fecha("2026-01-01");
        let desde = fecha("2026-12-20");
        let hasta = fecha("2027-01-05");
        assert_eq!(ocurrencias_entre(navidad, true, desde, hasta), vec![fecha("2026-12-25")]);
        assert_eq!(ocurrencias_entre(anio_nuevo, true, desde, hasta), vec![fecha("2027-01-01")]);
    }

    #[test]
    fn recurrente_de_2027_no_ocurre_en_2026() {
        let f = fecha("2027-03-10");
        assert!(ocurrencias_entre(f, true, fecha("2026-01-01"), fecha("2026-12-31")).is_empty());
        assert_eq!(
            ocurrencias_entre(f, true, fecha("2026-01-01"), fecha("2028-12-31")),
            vec![fecha("2027-03-10"), fecha("2028-03-10")]
        );
    }

    #[test]
    fn choque_de_dos_unicos_solo_si_misma_fecha() {
        assert!(chocan((fecha("2026-02-16"), false), (fecha("2026-02-16"), false)));
        assert!(!chocan((fecha("2026-02-16"), false), (fecha("2027-02-16"), false)));
    }

    #[test]
    fn choque_de_recurrente_con_unico_segun_el_anio() {
        let recurrente = (fecha("2026-12-25"), true);
        assert!(chocan(recurrente, (fecha("2026-12-25"), false)));
        assert!(chocan((fecha("2030-12-25"), false), recurrente));
        assert!(!chocan(recurrente, (fecha("2025-12-25"), false)));
        assert!(!chocan((fecha("2030-12-24"), false), recurrente));
    }

    #[test]
    fn choque_de_dos_recurrentes_con_mismo_dia_y_mes() {
        assert!(chocan((fecha("2026-12-25"), true), (fecha("2030-12-25"), true)));
        assert!(!chocan((fecha("2026-12-25"), true), (fecha("2026-12-26"), true)));
    }

    #[test]
    fn fecha_del_choque_es_la_de_la_ocurrencia_compartida() {
        let unico_2027 = (fecha("2027-02-16"), false);
        assert_eq!(fecha_del_choque((fecha("2026-02-16"), true), unico_2027), Some(fecha("2027-02-16")));
        assert_eq!(fecha_del_choque(unico_2027, (fecha("2026-02-16"), true)), Some(fecha("2027-02-16")));
        assert_eq!(
            fecha_del_choque((fecha("2026-12-25"), true), (fecha("2030-12-25"), true)),
            Some(fecha("2030-12-25"))
        );
        assert_eq!(fecha_del_choque(unico_2027, (fecha("2026-02-16"), false)), None);
    }
}
