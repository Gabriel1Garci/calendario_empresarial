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

/// Roles que pueden abrir la pantalla de usuarios (RRHH solo para leer y asignar contraseñas temporales).
const rolesConAccesoAUsuarios = {'admin', 'rrhh'};

/// Roles que administran la organización: departamentos, feriados y catálogos.
const rolesConAccesoAOrganizacion = {'rrhh'};

/// Espejo de la regla de la API (spec 3): RRHH asigna a colaborador, supervisor y gerencia; el Admin solo a RRHH.
/// La API es quien manda; esto solo decide en qué filas se muestra el botón.
bool puedeAsignarContrasenaTemporal(String rolActor, String rolObjetivo) {
  switch (rolActor) {
    case 'rrhh':
      return const {'colaborador', 'supervisor', 'gerencia'}.contains(rolObjetivo);
    case 'admin':
      return rolObjetivo == 'rrhh';
    default:
      return false;
  }
}

/// Roles que pueden pedir vacaciones y permisos.
const rolesQueSolicitan = {'colaborador', 'supervisor', 'rrhh'};

/// Roles que aprueban solicitudes (el supervisor las de su departamento; RRHH todas).
const rolesQueAprueban = {'supervisor', 'rrhh'};
