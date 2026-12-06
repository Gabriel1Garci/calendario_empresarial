// Patrón Tabla de traducción (etiquetas de rol). Datos compartidos: los cinco roles de la API y el nombre con que se muestran a las personas.
// Vive aquí para que la pantalla de inicio y el formulario de usuarios usen la misma lista.

/// Rol (como lo envía la API) -> nombre en español. El orden del mapa es el de las listas desplegables.
const nombresDeRol = {
  'colaborador': 'Colaborador',
  'supervisor': 'Supervisor',
  'rrhh': 'Recursos Humanos',
  'gerencia': 'Gerencia',
  'admin': 'Administrador',
};

/// Roles que gestionan usuarios. RRHH no ve al Admin: la API no se lo entrega.
const rolesConAccesoAUsuarios = {'admin', 'rrhh'};

/// Roles que administran la organización: departamentos, feriados y catálogos.
const rolesConAccesoAOrganizacion = {'rrhh'};

/// Roles que RRHH puede crear, dar y quitar. El rol RRHH lo maneja solo el Admin.
const _rolesQueManejaRrhh = {'colaborador', 'supervisor', 'gerencia'};

/// Roles que el actor puede dar a un usuario, en el orden de las listas desplegables.
Set<String> rolesQuePuedeDar(String rolActor) => switch (rolActor) {
  'admin' => nombresDeRol.keys.toSet(),
  'rrhh' => _rolesQueManejaRrhh,
  _ => const {},
};

/// ¿El actor puede cambiarle el rol a alguien que hoy tiene `rolObjetivo`?
bool puedeCambiarRol(String rolActor, String rolObjetivo) => rolesQuePuedeDar(rolActor).contains(rolObjetivo);

/// ¿El actor puede editar, activar, desactivar y desbloquear a ese usuario? RRHH no se gestiona a sí mismo.
bool puedeGestionarUsuario(
  String rolActor, {
  required int idActor,
  required int idObjetivo,
  required String rolObjetivo,
}) => switch (rolActor) {
  'admin' => true,
  'rrhh' => rolObjetivo != 'admin' && idActor != idObjetivo,
  _ => false,
};

/// Espejo de la regla de la API (diseño de ajustes 2026-12-05): RRHH asigna a colaborador, supervisor y gerencia;
/// el Admin a cualquiera menos a otro Admin.
/// La API es quien manda; esto solo decide en qué filas se muestra el botón.
bool puedeAsignarContrasenaTemporal(String rolActor, String rolObjetivo) {
  switch (rolActor) {
    case 'rrhh':
      return _rolesQueManejaRrhh.contains(rolObjetivo);
    case 'admin':
      return rolObjetivo != 'admin';
    default:
      return false;
  }
}

/// Roles que pueden pedir vacaciones y permisos.
const rolesQueSolicitan = {'colaborador', 'supervisor', 'rrhh'};

/// Roles que registran horas extra (RRHH, Gerencia y Admin no).
const rolesQueRegistranHorasExtra = {'colaborador', 'supervisor'};

/// Roles que aprueban solicitudes (el supervisor las de su departamento; RRHH todas).
const rolesQueAprueban = {'supervisor', 'rrhh'};

/// Roles que tienen la pantalla Calendario (el Admin no: no pide ni aprueba días).
const rolesConCalendario = {'colaborador', 'supervisor', 'rrhh', 'gerencia'};

/// Roles que ven a toda la empresa en el calendario y pueden filtrar por departamento.
const rolesQueVenTodaLaEmpresa = {'rrhh', 'gerencia'};

/// Roles que generan, revisan y cierran la planilla.
const rolesConPlanilla = {'rrhh'};

/// Roles que ven el Panel de Gerencia (menú Reportes).
const rolesConPanelGerencia = {'gerencia', 'rrhh'};

/// Roles que consultan la auditoría (menú Reportes). A RRHH la API le oculta los eventos del Admin.
const rolesConAuditoria = {'rrhh', 'admin'};
