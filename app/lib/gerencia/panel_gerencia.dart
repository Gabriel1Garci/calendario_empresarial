// Patrón Objeto de valor (modelo de datos): el panel de Gerencia tal como lo envía la API (contrato §1), ya convertido
// a clases. Los decimales (horas, días, montos) se conservan como texto: nunca pasan por `double`.

import '../planilla/planilla_api.dart' show PersonaResumen;

List<Map<String, dynamic>> _objetos(Object? json) => [
  for (final o in (json as List<dynamic>? ?? const [])) o as Map<String, dynamic>,
];

/// Departamento con su nombre, como aparece en el filtro y en las tablas.
class DepartamentoResumen {
  final int id;
  final String nombre;

  const DepartamentoResumen({required this.id, required this.nombre});

  factory DepartamentoResumen.fromJson(Map<String, dynamic> json) =>
      DepartamentoResumen(id: json['id'] as int, nombre: json['nombre'] as String);

  /// `null` si la persona no tiene departamento.
  static DepartamentoResumen? opcional(Object? json) =>
      json == null ? null : DepartamentoResumen.fromJson(json as Map<String, dynamic>);
}

/// Mes que muestran el ranking y las horas extra.
class PeriodoPanel {
  final int anio;
  final int mes;

  const PeriodoPanel({required this.anio, required this.mes});

  factory PeriodoPanel.fromJson(Map<String, dynamic> json) =>
      PeriodoPanel(anio: json['anio'] as int, mes: json['mes'] as int);
}

/// Quién está fuera hoy en un departamento, separado por motivo.
class FueraHoyDepartamento {
  final DepartamentoResumen departamento;
  final List<PersonaResumen> vacaciones;
  final List<PersonaResumen> permisos;
  final List<PersonaResumen> ausencias;

  const FueraHoyDepartamento({
    required this.departamento,
    required this.vacaciones,
    required this.permisos,
    required this.ausencias,
  });

  factory FueraHoyDepartamento.fromJson(Map<String, dynamic> json) => FueraHoyDepartamento(
    departamento: DepartamentoResumen.fromJson(json['departamento'] as Map<String, dynamic>),
    vacaciones: PersonaResumen.lista(json['vacaciones']),
    permisos: PersonaResumen.lista(json['permisos']),
    ausencias: PersonaResumen.lista(json['ausencias']),
  );
}

/// Una fila del ranking de ausencias, tardanzas y permisos por persona.
class FilaRanking {
  final PersonaResumen persona;
  final DepartamentoResumen? departamento;
  final int ausenciasJustificadas;
  final int ausenciasInjustificadas;
  final int tardanzas;
  final int minutosTardanza;
  final String diasPermiso;
  final String horasPermiso;

  const FilaRanking({
    required this.persona,
    required this.departamento,
    required this.ausenciasJustificadas,
    required this.ausenciasInjustificadas,
    required this.tardanzas,
    required this.minutosTardanza,
    required this.diasPermiso,
    required this.horasPermiso,
  });

  factory FilaRanking.fromJson(Map<String, dynamic> json) => FilaRanking(
    persona: PersonaResumen.fromJson(json['persona'] as Map<String, dynamic>),
    departamento: DepartamentoResumen.opcional(json['departamento']),
    ausenciasJustificadas: json['ausencias_justificadas'] as int,
    ausenciasInjustificadas: json['ausencias_injustificadas'] as int,
    tardanzas: json['tardanzas'] as int,
    minutosTardanza: json['minutos_tardanza'] as int,
    diasPermiso: json['dias_permiso'].toString(),
    horasPermiso: json['horas_permiso'].toString(),
  );
}

/// Horas extra pagadas de un departamento (texto del departamento al cerrar la planilla).
class HorasExtraDepartamento {
  final String departamento;
  final String horas;
  final String montoPagado;

  const HorasExtraDepartamento({required this.departamento, required this.horas, required this.montoPagado});

  factory HorasExtraDepartamento.fromJson(Map<String, dynamic> json) => HorasExtraDepartamento(
    departamento: json['departamento'] as String,
    horas: json['horas'].toString(),
    montoPagado: json['monto_pagado'].toString(),
  );
}

/// Persona con sus días de vacaciones disponibles (en las listas de saldo).
class SaldoPersona {
  final PersonaResumen persona;
  final DepartamentoResumen? departamento;
  final String disponibles;

  const SaldoPersona({required this.persona, required this.departamento, required this.disponibles});

  factory SaldoPersona.fromJson(Map<String, dynamic> json) => SaldoPersona(
    persona: PersonaResumen.fromJson(json['persona'] as Map<String, dynamic>),
    departamento: DepartamentoResumen.opcional(json['departamento']),
    disponibles: json['disponibles'].toString(),
  );
}

/// Solicitud que lleva más de dos días esperando una decisión.
class SolicitudAntigua {
  final int id;
  final PersonaResumen persona;
  final DepartamentoResumen? departamento;

  /// `vacaciones`, `permiso_dia` o `permiso_horas`.
  final String tipo;

  /// `pendiente_supervisor` o `pendiente_rrhh`.
  final String estado;

  /// Fecha y hora de envío, en UTC.
  final DateTime enviadaEn;
  final int diasEsperando;

  const SolicitudAntigua({
    required this.id,
    required this.persona,
    required this.departamento,
    required this.tipo,
    required this.estado,
    required this.enviadaEn,
    required this.diasEsperando,
  });

  factory SolicitudAntigua.fromJson(Map<String, dynamic> json) => SolicitudAntigua(
    id: json['id'] as int,
    persona: PersonaResumen.fromJson(json['persona'] as Map<String, dynamic>),
    departamento: DepartamentoResumen.opcional(json['departamento']),
    tipo: json['tipo'] as String,
    estado: json['estado'] as String,
    enviadaEn: DateTime.parse(json['enviada_en'] as String),
    diasEsperando: json['dias_esperando'] as int,
  );
}

/// Todo lo que muestra la pantalla Panel de Gerencia.
class PanelGerencia {
  final PeriodoPanel periodo;

  /// Fecha de hoy según la API (`AAAA-MM-DD`, hora de Panamá).
  final String hoy;
  final List<DepartamentoResumen> departamentos;
  final List<FueraHoyDepartamento> fueraHoy;
  final List<FilaRanking> ranking;
  final List<HorasExtraDepartamento> horasExtra;
  final List<SaldoPersona> saldosMasDe30;
  final List<SaldoPersona> saldosNegativos;
  final int pendientesTotal;
  final int pendientesMasDe2Dias;
  final List<SolicitudAntigua> pendientesAntiguas;

  const PanelGerencia({
    required this.periodo,
    required this.hoy,
    required this.departamentos,
    required this.fueraHoy,
    required this.ranking,
    required this.horasExtra,
    required this.saldosMasDe30,
    required this.saldosNegativos,
    required this.pendientesTotal,
    required this.pendientesMasDe2Dias,
    required this.pendientesAntiguas,
  });

  factory PanelGerencia.fromJson(Map<String, dynamic> json) {
    final saldos = json['saldos'] as Map<String, dynamic>;
    final pendientes = json['pendientes'] as Map<String, dynamic>;
    return PanelGerencia(
      periodo: PeriodoPanel.fromJson(json['periodo'] as Map<String, dynamic>),
      hoy: json['hoy'] as String,
      departamentos: [for (final d in _objetos(json['departamentos'])) DepartamentoResumen.fromJson(d)],
      fueraHoy: [for (final f in _objetos(json['fuera_hoy'])) FueraHoyDepartamento.fromJson(f)],
      ranking: [for (final f in _objetos(json['ranking'])) FilaRanking.fromJson(f)],
      horasExtra: [for (final h in _objetos(json['horas_extra'])) HorasExtraDepartamento.fromJson(h)],
      saldosMasDe30: [for (final s in _objetos(saldos['mas_de_30'])) SaldoPersona.fromJson(s)],
      saldosNegativos: [for (final s in _objetos(saldos['negativos'])) SaldoPersona.fromJson(s)],
      pendientesTotal: pendientes['total'] as int,
      pendientesMasDe2Dias: pendientes['mas_de_2_dias'] as int,
      pendientesAntiguas: [for (final s in _objetos(pendientes['antiguas'])) SolicitudAntigua.fromJson(s)],
    );
  }

  /// Personas distintas fuera hoy (una persona no puede estar en dos departamentos, pero se cuenta por id).
  int get personasFueraHoy => {
    for (final f in fueraHoy)
      for (final p in [...f.vacaciones, ...f.permisos, ...f.ausencias]) p.id,
  }.length;
}
