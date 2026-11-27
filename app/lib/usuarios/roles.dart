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
