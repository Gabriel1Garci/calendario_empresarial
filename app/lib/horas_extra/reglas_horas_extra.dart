// Texto puro: las reglas reales de Horas extra para el panel "Cómo funciona".
// Cambia solo en lo que depende del rol: quién aprueba el registro.

/// Reglas del panel; el supervisor no tiene quien lo apruebe: lo suyo va directo a RRHH.
List<String> reglasDeHorasExtra({required bool esSupervisor}) => [
  'Registra horas que ya ocurrieron: hasta 60 días atrás y nunca antes de la fecha de ingreso.',
  'Deben ser fuera de tu horario, salvo en un día libre o un feriado. RRHH lo comprueba otra vez al confirmar.',
  'Las horas van en bloques de 30 minutos. Si pasan de la medianoche, marca "Termina al día siguiente".',
  'El recargo lo calcula el sistema; lo verás en el desglose de cada registro.',
  esSupervisor
      ? 'Lo tuyo no necesita aprobación de supervisor: va directo a RRHH, que lo confirma.'
      : 'Primero el supervisor aprueba y RRHH confirma. Si lo rechazan, verás el motivo.',
  'La ley fija topes de 3 h al día y 9 h por semana. Si los superas, el exceso lleva un recargo adicional, '
      'pero puedes registrar las horas igual.',
];
