// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/departamentos` y entrega
// objetos `Departamento` en vez de JSON suelto, para que las pantallas no conozcan las rutas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

/// Días de la semana como los envía la API, en orden de lunes a domingo.
const diasDeLaSemana = ['lun', 'mar', 'mie', 'jue', 'vie', 'sab', 'dom'];

/// Código del día -> abreviatura con que se muestra.
const etiquetasDeDia = {
  'lun': 'Lun',
  'mar': 'Mar',
  'mie': 'Mié',
  'jue': 'Jue',
  'vie': 'Vie',
  'sab': 'Sáb',
  'dom': 'Dom',
};

/// Tipo de jornada (como lo envía la API) -> texto en español.
const etiquetasDeJornada = {
  'diurna': 'diurna',
  'mixta_iniciada_de_dia': 'mixta iniciada de día',
  'mixta_iniciada_de_noche': 'mixta iniciada de noche',
  'nocturna': 'nocturna',
};

/// Persona que supervisa un departamento.
class SupervisorResumen {
  final int id;
  final String nombreCompleto;

  const SupervisorResumen({required this.id, required this.nombreCompleto});

  factory SupervisorResumen.fromJson(Map<String, dynamic> json) =>
      SupervisorResumen(id: json['id'] as int, nombreCompleto: json['nombre_completo'] as String);
}

/// Horario base vigente de un departamento.
class HorarioBase {
  final List<String> diasLaborables;
  final String horaEntrada;
  final String horaSalida;
  final int almuerzoMinutos;
  final String tipoJornada;

  /// Decimal en texto (por ejemplo "8"), para no perder precisión.
  final String horasEfectivas;

  const HorarioBase({
    required this.diasLaborables,
    required this.horaEntrada,
    required this.horaSalida,
    required this.almuerzoMinutos,
    required this.tipoJornada,
    required this.horasEfectivas,
  });

  factory HorarioBase.fromJson(Map<String, dynamic> json) => HorarioBase(
    diasLaborables: (json['dias_laborables'] as List<dynamic>).cast<String>(),
    horaEntrada: json['hora_entrada'] as String,
    horaSalida: json['hora_salida'] as String,
    almuerzoMinutos: json['almuerzo_minutos'] as int,
    tipoJornada: json['tipo_jornada'] as String,
    horasEfectivas: json['horas_efectivas'].toString(),
  );

  /// Días en orden de semana. Un solo bloque consecutivo se escribe "Lun–Vie"; si no, "Lun, Mié, Vie".
  String get _textoDeDias {
    final posiciones = diasDeLaSemana.where(diasLaborables.contains).map(diasDeLaSemana.indexOf).toList();
    if (posiciones.isEmpty) return '';
    final etiquetas = [for (final posicion in posiciones) etiquetasDeDia[diasDeLaSemana[posicion]]!];
    final sonConsecutivos = posiciones.last - posiciones.first == posiciones.length - 1;
    if (posiciones.length > 1 && sonConsecutivos) return '${etiquetas.first}–${etiquetas.last}';
    return etiquetas.join(', ');
  }

  /// Ejemplo: "Lun–Vie 08:00–17:00 · diurna".
  String get resumen => '$_textoDeDias $horaEntrada–$horaSalida · ${etiquetasDeJornada[tipoJornada] ?? tipoJornada}';
}

class Departamento {
  final int id;
  final String nombre;
  final SupervisorResumen? supervisor;
  final int limitePorDia;
  final int limitePorHora;
  final HorarioBase horario;
  final int cantidadPersonas;

  const Departamento({
    required this.id,
    required this.nombre,
    required this.supervisor,
    required this.limitePorDia,
    required this.limitePorHora,
    required this.horario,
    required this.cantidadPersonas,
  });

  factory Departamento.fromJson(Map<String, dynamic> json) => Departamento(
    id: json['id'] as int,
    nombre: json['nombre'] as String,
    supervisor: json['supervisor'] == null
        ? null
        : SupervisorResumen.fromJson(json['supervisor'] as Map<String, dynamic>),
    limitePorDia: json['limite_por_dia'] as int,
    limitePorHora: json['limite_por_hora'] as int,
    horario: HorarioBase.fromJson(json['horario'] as Map<String, dynamic>),
    cantidadPersonas: json['cantidad_personas'] as int,
  );
}

class DepartamentosApi {
  final ClienteApi _api;

  DepartamentosApi(this._api);

  Future<List<Departamento>> listar() async {
    final json = await _api.get('/departamentos') as List<dynamic>;
    return json.map((d) => Departamento.fromJson(d as Map<String, dynamic>)).toList();
  }

  Future<void> crear(String nombre) => _api.post('/departamentos', {'nombre': nombre});

  Future<void> editar(int id, String nombre, int? supervisorId) =>
      _api.put('/departamentos/$id', {'nombre': nombre, 'supervisor_id': supervisorId});

  Future<void> cambiarLimites(int id, int porDia, int porHora) =>
      _api.put('/departamentos/$id/limites', {'limite_por_dia': porDia, 'limite_por_hora': porHora});

  Future<void> cambiarHorario(
    int id, {
    required List<String> dias,
    required String entrada,
    required String salida,
    required int almuerzo,
  }) => _api.put('/departamentos/$id/horario', {
    'dias_laborables': dias,
    'hora_entrada': entrada,
    'hora_salida': salida,
    'almuerzo_minutos': almuerzo,
  });

  Future<List<SupervisorResumen>> candidatosSupervisor(int id) async {
    final json = await _api.get('/departamentos/$id/candidatos-supervisor') as List<dynamic>;
    return json.map((c) => SupervisorResumen.fromJson(c as Map<String, dynamic>)).toList();
  }
}

/// Punto único para obtener la API de departamentos; las pruebas sustituyen el cliente de red por debajo.
final departamentosApiProvider = Provider<DepartamentosApi>((ref) => DepartamentosApi(ref.watch(clienteApiProvider)));
