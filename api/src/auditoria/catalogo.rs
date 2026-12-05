//! Patrón Catálogo (tabla de datos pura): cada acción de auditoría conocida con su categoría y su texto en español.
//! Sin base de datos ni HTTP; es la única fuente de verdad de `accion_texto`, `categoria` y del filtro `tipo`.

use crate::error::ErrorApi;

/// Categoría de un evento de auditoría, tal como la muestra y filtra la web.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Categoria {
    Sesion,
    Usuarios,
    Organizacion,
    Solicitudes,
    Incidencias,
    HorasExtra,
    Saldo,
    Planilla,
    /// Acciones que no están en el catálogo; no se puede filtrar por ella.
    Otros,
}

/// Acciones conocidas: (acción, categoría, texto en español). Es la tabla del contrato de la API.
const ACCIONES: &[(&str, Categoria, &str)] = &[
    ("login_exitoso", Categoria::Sesion, "Inicio de sesión"),
    ("login_fallido", Categoria::Sesion, "Inicio de sesión fallido"),
    ("logout", Categoria::Sesion, "Cierre de sesión"),
    ("usuario_bloqueado", Categoria::Sesion, "Usuario bloqueado por intentos"),
    ("contrasena_cambiada", Categoria::Sesion, "Contraseña cambiada"),
    ("admin_inicial_creado", Categoria::Usuarios, "Administrador inicial creado"),
    ("usuario_creado", Categoria::Usuarios, "Usuario creado"),
    ("usuario_editado", Categoria::Usuarios, "Usuario editado"),
    ("usuario_desactivado", Categoria::Usuarios, "Usuario desactivado"),
    ("usuario_activado", Categoria::Usuarios, "Usuario activado"),
    ("usuario_desbloqueado", Categoria::Usuarios, "Usuario desbloqueado"),
    ("contrasena_temporal_asignada", Categoria::Usuarios, "Contraseña temporal asignada"),
    ("supervisor_quitado", Categoria::Organizacion, "Supervisor quitado"),
    ("departamento_creado", Categoria::Organizacion, "Departamento creado"),
    ("departamento_editado", Categoria::Organizacion, "Departamento editado"),
    ("limites_cambiados", Categoria::Organizacion, "Límites cambiados"),
    ("horario_cambiado", Categoria::Organizacion, "Horario cambiado"),
    ("feriado_creado", Categoria::Organizacion, "Feriado creado"),
    ("feriado_editado", Categoria::Organizacion, "Feriado editado"),
    ("tipo_permiso_creado", Categoria::Organizacion, "Tipo de permiso creado"),
    ("tipo_permiso_editado", Categoria::Organizacion, "Tipo de permiso editado"),
    ("motivo_creado", Categoria::Organizacion, "Motivo de ausencia creado"),
    ("motivo_editado", Categoria::Organizacion, "Motivo de ausencia editado"),
    ("recargos_cambiados", Categoria::Organizacion, "Recargos de horas extra cambiados"),
    ("solicitud_creada", Categoria::Solicitudes, "Solicitud enviada"),
    ("solicitud_reenviada", Categoria::Solicitudes, "Solicitud reenviada"),
    ("solicitud_cancelada", Categoria::Solicitudes, "Solicitud cancelada"),
    ("solicitud_aprobada_supervisor", Categoria::Solicitudes, "Solicitud aprobada por el supervisor"),
    ("solicitud_aprobada", Categoria::Solicitudes, "Solicitud aprobada"),
    ("solicitud_rechazada", Categoria::Solicitudes, "Solicitud rechazada"),
    ("solicitud_devuelta", Categoria::Solicitudes, "Solicitud devuelta"),
    ("incidencia_registrada", Categoria::Incidencias, "Ausencia o tardanza registrada"),
    ("incidencia_decidida", Categoria::Incidencias, "Ausencia o tardanza validada"),
    ("horas_extra_registradas", Categoria::HorasExtra, "Horas extra registradas"),
    ("horas_extra_aprobadas_supervisor", Categoria::HorasExtra, "Horas extra aprobadas por el supervisor"),
    ("horas_extra_confirmadas", Categoria::HorasExtra, "Horas extra confirmadas"),
    ("horas_extra_rechazadas", Categoria::HorasExtra, "Horas extra rechazadas"),
    ("saldo_ajustado", Categoria::Saldo, "Saldo ajustado"),
    ("planilla_generada", Categoria::Planilla, "Planilla generada"),
    ("planilla_recalculada", Categoria::Planilla, "Planilla recalculada"),
    ("bono_creado", Categoria::Planilla, "Bono agregado"),
    ("bono_editado", Categoria::Planilla, "Bono editado"),
    ("bono_quitado", Categoria::Planilla, "Bono quitado"),
    ("planilla_cerrada", Categoria::Planilla, "Planilla cerrada"),
    ("parametros_planilla_cambiados", Categoria::Planilla, "Parámetros de planilla cambiados"),
];

impl Categoria {
    /// Código de la categoría en la API (`solicitudes`, `horas_extra`, ...).
    pub fn codigo(self) -> &'static str {
        match self {
            Categoria::Sesion => "sesion",
            Categoria::Usuarios => "usuarios",
            Categoria::Organizacion => "organizacion",
            Categoria::Solicitudes => "solicitudes",
            Categoria::Incidencias => "incidencias",
            Categoria::HorasExtra => "horas_extra",
            Categoria::Saldo => "saldo",
            Categoria::Planilla => "planilla",
            Categoria::Otros => "otros",
        }
    }

    /// Convierte el valor del filtro `tipo`; `otros` y cualquier código desconocido dan 400 `tipo_invalido`.
    pub fn desde_codigo(codigo: &str) -> Result<Categoria, ErrorApi> {
        const FILTRABLES: [Categoria; 8] = [
            Categoria::Sesion,
            Categoria::Usuarios,
            Categoria::Organizacion,
            Categoria::Solicitudes,
            Categoria::Incidencias,
            Categoria::HorasExtra,
            Categoria::Saldo,
            Categoria::Planilla,
        ];
        FILTRABLES.into_iter().find(|categoria| categoria.codigo() == codigo).ok_or_else(|| ErrorApi::Validacion {
            codigo: "tipo_invalido",
            mensaje: "El tipo de evento no es válido.".into(),
        })
    }
}

/// Categoría de una acción; si no está en el catálogo, `Otros`.
pub fn categoria_de(accion: &str) -> Categoria {
    ACCIONES.iter().find(|(nombre, _, _)| *nombre == accion).map_or(Categoria::Otros, |(_, categoria, _)| *categoria)
}

/// Texto en español de una acción; si no está en el catálogo, la propia acción.
pub fn texto_de(accion: &str) -> String {
    ACCIONES.iter().find(|(nombre, _, _)| *nombre == accion).map_or_else(|| accion.to_string(), |(_, _, texto)| (*texto).to_string())
}

/// Acciones de una categoría, para el filtro `accion IN (...)`. `Otros` no tiene lista.
pub fn acciones_de(categoria: Categoria) -> Vec<&'static str> {
    ACCIONES.iter().filter(|(_, propia, _)| *propia == categoria).map(|(nombre, _, _)| *nombre).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La tabla del contrato, escrita aparte a propósito para detectar cualquier cambio accidental del catálogo.
    const ESPERADO: [(&str, &str, &str); 45] = [
        ("login_exitoso", "sesion", "Inicio de sesión"),
        ("login_fallido", "sesion", "Inicio de sesión fallido"),
        ("logout", "sesion", "Cierre de sesión"),
        ("usuario_bloqueado", "sesion", "Usuario bloqueado por intentos"),
        ("contrasena_cambiada", "sesion", "Contraseña cambiada"),
        ("admin_inicial_creado", "usuarios", "Administrador inicial creado"),
        ("usuario_creado", "usuarios", "Usuario creado"),
        ("usuario_editado", "usuarios", "Usuario editado"),
        ("usuario_desactivado", "usuarios", "Usuario desactivado"),
        ("usuario_activado", "usuarios", "Usuario activado"),
        ("usuario_desbloqueado", "usuarios", "Usuario desbloqueado"),
        ("contrasena_temporal_asignada", "usuarios", "Contraseña temporal asignada"),
        ("supervisor_quitado", "organizacion", "Supervisor quitado"),
        ("departamento_creado", "organizacion", "Departamento creado"),
        ("departamento_editado", "organizacion", "Departamento editado"),
        ("limites_cambiados", "organizacion", "Límites cambiados"),
        ("horario_cambiado", "organizacion", "Horario cambiado"),
        ("feriado_creado", "organizacion", "Feriado creado"),
        ("feriado_editado", "organizacion", "Feriado editado"),
        ("tipo_permiso_creado", "organizacion", "Tipo de permiso creado"),
        ("tipo_permiso_editado", "organizacion", "Tipo de permiso editado"),
        ("motivo_creado", "organizacion", "Motivo de ausencia creado"),
        ("motivo_editado", "organizacion", "Motivo de ausencia editado"),
        ("recargos_cambiados", "organizacion", "Recargos de horas extra cambiados"),
        ("solicitud_creada", "solicitudes", "Solicitud enviada"),
        ("solicitud_reenviada", "solicitudes", "Solicitud reenviada"),
        ("solicitud_cancelada", "solicitudes", "Solicitud cancelada"),
        ("solicitud_aprobada_supervisor", "solicitudes", "Solicitud aprobada por el supervisor"),
        ("solicitud_aprobada", "solicitudes", "Solicitud aprobada"),
        ("solicitud_rechazada", "solicitudes", "Solicitud rechazada"),
        ("solicitud_devuelta", "solicitudes", "Solicitud devuelta"),
        ("incidencia_registrada", "incidencias", "Ausencia o tardanza registrada"),
        ("incidencia_decidida", "incidencias", "Ausencia o tardanza validada"),
        ("horas_extra_registradas", "horas_extra", "Horas extra registradas"),
        ("horas_extra_aprobadas_supervisor", "horas_extra", "Horas extra aprobadas por el supervisor"),
        ("horas_extra_confirmadas", "horas_extra", "Horas extra confirmadas"),
        ("horas_extra_rechazadas", "horas_extra", "Horas extra rechazadas"),
        ("saldo_ajustado", "saldo", "Saldo ajustado"),
        ("planilla_generada", "planilla", "Planilla generada"),
        ("planilla_recalculada", "planilla", "Planilla recalculada"),
        ("bono_creado", "planilla", "Bono agregado"),
        ("bono_editado", "planilla", "Bono editado"),
        ("bono_quitado", "planilla", "Bono quitado"),
        ("planilla_cerrada", "planilla", "Planilla cerrada"),
        ("parametros_planilla_cambiados", "planilla", "Parámetros de planilla cambiados"),
    ];

    #[test]
    fn cada_accion_conocida_tiene_categoria_y_texto() {
        for (accion, categoria, texto) in ESPERADO {
            assert_eq!(categoria_de(accion).codigo(), categoria, "categoría de {accion}");
            assert_eq!(texto_de(accion), texto, "texto de {accion}");
        }
        assert_eq!(ACCIONES.len(), ESPERADO.len());
    }

    #[test]
    fn accion_desconocida_va_a_otros() {
        assert_eq!(categoria_de("algo_nuevo"), Categoria::Otros);
        assert_eq!(categoria_de("algo_nuevo").codigo(), "otros");
        assert_eq!(texto_de("algo_nuevo"), "algo_nuevo");
    }

    #[test]
    fn tipo_desde_codigo() {
        assert_eq!(Categoria::desde_codigo("solicitudes").unwrap(), Categoria::Solicitudes);
        for malo in ["otros", "xyz"] {
            match Categoria::desde_codigo(malo) {
                Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "tipo_invalido"),
                otro => panic!("se esperaba tipo_invalido para {malo}, salió {otro:?}"),
            }
        }
    }

    #[test]
    fn acciones_de_es_inversa_de_categoria_de() {
        let categorias = [
            Categoria::Sesion,
            Categoria::Usuarios,
            Categoria::Organizacion,
            Categoria::Solicitudes,
            Categoria::Incidencias,
            Categoria::HorasExtra,
            Categoria::Saldo,
            Categoria::Planilla,
        ];
        let mut total = 0;
        for categoria in categorias {
            let acciones = acciones_de(categoria);
            assert!(!acciones.is_empty());
            for accion in &acciones {
                assert_eq!(categoria_de(accion), categoria);
            }
            total += acciones.len();
        }
        assert_eq!(total, ESPERADO.len());
        assert!(acciones_de(Categoria::Otros).is_empty());
    }
}
