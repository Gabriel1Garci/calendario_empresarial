// Texto puro: las reglas reales de Ausencias y tardanzas para el panel "Cómo funciona".
// Cambia solo en lo que depende del rol: quién valida el registro.

/// Reglas del panel; RRHH registra ya validado y los demás esperan su decisión.
List<String> reglasDeIncidencias({required bool esRrhh}) => [
  'Registra hechos que ya ocurrieron: hasta 60 días atrás y nunca antes de la fecha de ingreso.',
  'Una ausencia abarca como máximo 31 días calendario; solo cuentan los días laborables que no son feriados.',
  'En una tardanza escribes la hora de llegada y el sistema calcula los minutos desde la hora de entrada. '
      'Los minutos que cubra un permiso por horas aprobado, al inicio o a mitad del turno, no se cuentan; '
      'si llegaste dentro de uno, no se registra.',
  'Elige un motivo de la lista o escribe uno en "Otro".',
  'No puede haber dos registros el mismo día, ni una ausencia sobre un día cubierto por vacaciones o un permiso '
      '(de día o por horas) aprobados.',
  esRrhh
      ? 'Lo que registres queda validado de inmediato con la decisión que elijas, para ti o para otro empleado.'
      : 'RRHH revisa cada registro y lo marca como justificado o injustificado.',
];
