//! Reglas puras del departamento (sin base de datos ni HTTP): días y horas del horario base,
//! cupos de ausencia y conflictos al bajarlos. Patrón: funciones puras de validación.

use chrono::{NaiveDate, NaiveTime, Timelike, Weekday};

use crate::error::ErrorApi;
use crate::horas_extra::{validar_horario, TipoJornada};

/// Días de la semana con su código de tres letras, de lunes a domingo.
const DIAS_Y_CODIGOS: [(Weekday, &str); 7] = [
    (Weekday::Mon, "lun"),
    (Weekday::Tue, "mar"),
    (Weekday::Wed, "mie"),
    (Weekday::Thu, "jue"),
    (Weekday::Fri, "vie"),
    (Weekday::Sat, "sab"),
    (Weekday::Sun, "dom"),
];

/// Cupo mínimo de personas ausentes a la vez.
pub const LIMITE_MINIMO: u32 = 1;
/// Cupo máximo de personas ausentes a la vez.
pub const LIMITE_MAXIMO: u32 = 999;
/// Cantidad de días laborables permitida: la planilla solo define días trabajados con 1 o 2 días libres.
const DIAS_LABORABLES_PERMITIDOS: [usize; 2] = [5, 6];
/// Máximo de minutos de almuerzo de un horario.
const ALMUERZO_MAXIMO_MINUTOS: u32 = 180;

/// Personas aprobadas ausentes en un día completo.
pub struct OcupacionDia {
    pub fecha: NaiveDate,
    pub personas: u32,
}

/// Personas aprobadas ausentes en una franja horaria que empieza en `inicio`.
pub struct OcupacionFranja {
    pub fecha: NaiveDate,
    pub inicio: NaiveTime,
    pub personas: u32,
}

/// Código de tres letras de un día de la semana.
fn codigo_de_dia(dia: Weekday) -> &'static str {
    DIAS_Y_CODIGOS.iter().find(|(d, _)| *d == dia).map(|(_, c)| *c).expect("todos los días están en la tabla")
}

/// Convierte códigos ("lun", "vie") en días ordenados de lunes a domingo; rechaza vacío, desconocidos y repetidos.
pub fn dias_desde_codigos(codigos: &[String]) -> Result<Vec<Weekday>, ErrorApi> {
    let invalido = || ErrorApi::Validacion {
        codigo: "dias_laborables_invalidos",
        mensaje: "Los días laborables deben ser uno o más de: lun, mar, mie, jue, vie, sab, dom, sin repetir.".into(),
    };
    if codigos.is_empty() {
        return Err(invalido());
    }
    let mut elegidos = Vec::new();
    for codigo in codigos {
        let (dia, _) = DIAS_Y_CODIGOS.iter().find(|(_, c)| c == codigo).ok_or_else(invalido)?;
        if elegidos.contains(dia) {
            return Err(invalido());
        }
        elegidos.push(*dia);
    }
    elegidos.sort_by_key(|dia| dia.num_days_from_monday());
    Ok(elegidos)
}

/// Convierte días en sus códigos de tres letras, en el mismo orden.
pub fn dias_a_codigos(dias: &[Weekday]) -> Vec<String> {
    dias.iter().map(|dia| codigo_de_dia(*dia).to_string()).collect()
}

/// Une los días en un texto separado por comas ("lun,mar"), como se guarda en la base.
pub fn dias_a_texto(dias: &[Weekday]) -> String {
    dias_a_codigos(dias).join(",")
}

/// Lee el texto guardado en la base ("lun,mar") ignorando vacíos y códigos desconocidos.
pub fn dias_desde_texto(texto: &str) -> Vec<Weekday> {
    texto
        .split(',')
        .filter(|codigo| !codigo.is_empty())
        .filter_map(|codigo| DIAS_Y_CODIGOS.iter().find(|(_, c)| *c == codigo).map(|(dia, _)| *dia))
        .collect()
}

/// Lee una hora "HH:MM"; si no tiene ese formato responde 400 `hora_invalida`.
pub fn hora_desde_texto(texto: &str) -> Result<NaiveTime, ErrorApi> {
    NaiveTime::parse_from_str(texto, "%H:%M").map_err(|_| ErrorApi::Validacion {
        codigo: "hora_invalida",
        mensaje: format!("La hora \"{texto}\" no es válida; usa el formato HH:MM."),
    })
}

/// Escribe una hora como "HH:MM".
pub fn hora_a_texto(hora: NaiveTime) -> String {
    hora.format("%H:%M").to_string()
}

/// Valida días, bloques de media hora, almuerzo y máximo legal; devuelve el tipo de jornada deducido.
pub fn validar_horario_base(
    dias: &[Weekday],
    entrada: NaiveTime,
    salida: NaiveTime,
    almuerzo_minutos: u32,
) -> Result<TipoJornada, ErrorApi> {
    if !DIAS_LABORABLES_PERMITIDOS.contains(&dias.len()) {
        return Err(ErrorApi::Validacion {
            codigo: "dias_laborables_invalidos",
            mensaje: "El horario debe tener 5 o 6 días laborables (1 o 2 días libres por semana).".into(),
        });
    }
    if ![entrada, salida].iter().all(|hora| hora.minute() % 30 == 0 && hora.second() == 0) {
        return Err(ErrorApi::Validacion {
            codigo: "horario_fuera_de_bloques",
            mensaje: "La entrada y la salida deben caer en punto o y media (minuto :00 o :30).".into(),
        });
    }
    if almuerzo_minutos > ALMUERZO_MAXIMO_MINUTOS {
        return Err(ErrorApi::Validacion {
            codigo: "almuerzo_invalido",
            mensaje: format!("El almuerzo debe durar entre 0 y {ALMUERZO_MAXIMO_MINUTOS} minutos."),
        });
    }
    validar_horario(entrada, salida, almuerzo_minutos)
}

/// Verifica que los dos cupos estén entre `LIMITE_MINIMO` y `LIMITE_MAXIMO`.
pub fn validar_limites(por_dia: u32, por_hora: u32) -> Result<(), ErrorApi> {
    let rango = LIMITE_MINIMO..=LIMITE_MAXIMO;
    if rango.contains(&por_dia) && rango.contains(&por_hora) {
        Ok(())
    } else {
        Err(ErrorApi::Validacion {
            codigo: "limite_invalido",
            mensaje: format!("Los límites deben estar entre {LIMITE_MINIMO} y {LIMITE_MAXIMO}."),
        })
    }
}

/// Texto "persona" o "personas" según la cantidad.
fn personas_en_texto(cantidad: u32) -> String {
    format!("{cantidad} {}", if cantidad == 1 { "persona" } else { "personas" })
}

/// Rechaza (409) bajar los cupos por debajo de lo ya aprobado y lista los días y franjas en conflicto.
pub fn validar_baja_de_limites(
    por_dia: u32,
    por_hora: u32,
    dias: &[OcupacionDia],
    franjas: &[OcupacionFranja],
) -> Result<(), ErrorApi> {
    let mut dias_en_conflicto: Vec<&OcupacionDia> = dias.iter().filter(|d| d.personas > por_dia).collect();
    dias_en_conflicto.sort_by_key(|d| d.fecha);
    let mut franjas_en_conflicto: Vec<&OcupacionFranja> = franjas.iter().filter(|f| f.personas > por_hora).collect();
    franjas_en_conflicto.sort_by_key(|f| (f.fecha, f.inicio));

    let mut detalles: Vec<String> = dias_en_conflicto
        .iter()
        .map(|d| format!("{} ({})", d.fecha.format("%d/%m/%Y"), personas_en_texto(d.personas)))
        .collect();
    detalles.extend(franjas_en_conflicto.iter().map(|f| {
        format!("{} {} ({})", f.fecha.format("%d/%m/%Y"), hora_a_texto(f.inicio), personas_en_texto(f.personas))
    }));
    if detalles.is_empty() {
        return Ok(());
    }
    Err(ErrorApi::Conflicto {
        codigo: "limite_menor_que_aprobado",
        mensaje: format!("No puedes bajar el límite: ya hay más personas aprobadas en: {}.", detalles.join(", ")),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn s(codigos: &[&str]) -> Vec<String> {
        codigos.iter().map(|c| c.to_string()).collect()
    }
    fn h(texto: &str) -> NaiveTime {
        NaiveTime::parse_from_str(texto, "%H:%M").unwrap()
    }
    fn f(texto: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texto, "%Y-%m-%d").unwrap()
    }
    fn lun_vie() -> Vec<Weekday> {
        vec![Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri]
    }

    #[test]
    fn dias_se_ordenan_y_validan() {
        assert_eq!(dias_desde_codigos(&s(&["vie", "lun"])).unwrap(), vec![Weekday::Mon, Weekday::Fri]);
        for malos in [vec![], s(&["lunes"]), s(&["lun", "lun"])] {
            assert!(matches!(
                dias_desde_codigos(&malos),
                Err(ErrorApi::Validacion { codigo: "dias_laborables_invalidos", .. })
            ));
        }
        assert_eq!(dias_a_texto(&[Weekday::Mon, Weekday::Tue]), "lun,mar");
        assert_eq!(dias_desde_texto("lun,mar"), vec![Weekday::Mon, Weekday::Tue]);
    }

    #[test]
    fn horario_diurno_por_defecto_es_valido() {
        assert_eq!(validar_horario_base(&lun_vie(), h("08:00"), h("17:00"), 60).unwrap(), TipoJornada::Diurna);
    }

    #[test]
    fn horario_con_4_o_7_dias_se_rechaza() {
        let cuatro = &lun_vie()[..4];
        let siete = [lun_vie(), vec![Weekday::Sat, Weekday::Sun]].concat();
        for dias in [cuatro, &siete[..]] {
            assert!(matches!(
                validar_horario_base(dias, h("08:00"), h("17:00"), 60),
                Err(ErrorApi::Validacion { codigo: "dias_laborables_invalidos", .. })
            ));
        }
    }

    #[test]
    fn horario_de_6_dias_es_valido() {
        let seis = [lun_vie(), vec![Weekday::Sat]].concat();
        assert_eq!(validar_horario_base(&seis, h("07:00"), h("15:00"), 60).unwrap(), TipoJornada::Diurna);
        assert!(validar_horario_base(&lun_vie(), h("07:00"), h("15:00"), 60).is_ok());
    }

    #[test]
    fn horario_nocturno_que_cruza_medianoche() {
        assert_eq!(validar_horario_base(&lun_vie(), h("22:00"), h("06:00"), 60).unwrap(), TipoJornada::Nocturna);
        assert!(matches!(
            validar_horario_base(&lun_vie(), h("21:00"), h("06:00"), 60),
            Err(ErrorApi::Validacion { codigo: "horario_excede_maximo_legal", .. })
        ));
    }

    #[test]
    fn horario_fuera_de_bloques_y_almuerzo_invalido() {
        assert!(matches!(
            validar_horario_base(&lun_vie(), h("08:15"), h("17:00"), 60),
            Err(ErrorApi::Validacion { codigo: "horario_fuera_de_bloques", .. })
        ));
        assert!(matches!(
            validar_horario_base(&lun_vie(), h("08:00"), h("17:00"), 181),
            Err(ErrorApi::Validacion { codigo: "almuerzo_invalido", .. })
        ));
        assert!(matches!(
            validar_horario_base(&[], h("08:00"), h("17:00"), 60),
            Err(ErrorApi::Validacion { codigo: "dias_laborables_invalidos", .. })
        ));
    }

    #[test]
    fn hora_en_texto() {
        assert_eq!(hora_a_texto(hora_desde_texto("07:30").unwrap()), "07:30");
        assert!(hora_desde_texto("7h").is_err());
    }

    #[test]
    fn limites_entre_1_y_999() {
        assert!(validar_limites(1, 999).is_ok());
        assert!(validar_limites(0, 1).is_err());
        assert!(validar_limites(1, 1000).is_err());
    }

    #[test]
    fn bajar_limite_con_aprobaciones_lista_los_conflictos() {
        let dias = [
            OcupacionDia { fecha: f("2026-12-04"), personas: 1 },
            OcupacionDia { fecha: f("2026-12-03"), personas: 2 },
        ];
        let franjas = [OcupacionFranja { fecha: f("2026-12-04"), inicio: h("10:00"), personas: 3 }];
        let Err(ErrorApi::Conflicto { codigo, mensaje }) = validar_baja_de_limites(1, 2, &dias, &franjas) else {
            panic!()
        };
        assert_eq!(codigo, "limite_menor_que_aprobado");
        assert_eq!(
            mensaje,
            "No puedes bajar el límite: ya hay más personas aprobadas en: 03/12/2026 (2 personas), 04/12/2026 10:00 (3 personas)."
        );
        assert!(validar_baja_de_limites(2, 3, &dias, &franjas).is_ok());
    }
}
