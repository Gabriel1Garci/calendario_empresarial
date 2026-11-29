// Patrón Repositorio / cliente de la API: agrupa las llamadas de saldo (`/api/saldo/mio`) y entrega objetos
// (`DetalleSaldo`, `SaldoDias`, `AvisoSaldo`) en vez de JSON suelto. También guarda las funciones puras de días.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';

/// Días entre dos fechas contando ambos extremos (fines de semana y feriados incluidos, como descuenta la API).
/// Usa `DateTime.utc` para que un cambio de hora no reste ni sume horas a la diferencia.
int diasCalendario(DateTime inicio, DateTime fin) {
  final desde = DateTime.utc(inicio.year, inicio.month, inicio.day);
  final hasta = DateTime.utc(fin.year, fin.month, fin.day);
  return hasta.difference(desde).inDays + 1;
}

/// Días como se muestran: máximo 2 decimales sin ceros sobrantes ("8.64", "7.5", "22") y signo menos tipográfico.
String textoDeDias(num dias) {
  var texto = dias.toStringAsFixed(2);
  if (texto.contains('.')) texto = texto.replaceFirst(RegExp(r'\.?0+$'), '');
  return texto.replaceFirst('-', '−');
}

/// Un decimal de la API ("1.5", normalmente texto) con signo explícito: "+12.5", "−3".
String diasConSigno(String dias) => dias.startsWith('-') ? '−${dias.substring(1)}' : '+$dias';

/// Advertencia de saldo: lo que quedaría si se aprueba una solicitud de vacaciones.
class AvisoSaldo {
  final int saldoActual;
  final int diasSolicitados;
  final int saldoResultante;
  final bool negativo;

  const AvisoSaldo({
    required this.saldoActual,
    required this.diasSolicitados,
    required this.saldoResultante,
    required this.negativo,
  });

  factory AvisoSaldo.fromJson(Map<String, dynamic> json) => AvisoSaldo(
    saldoActual: json['saldo_actual'] as int,
    diasSolicitados: json['dias_solicitados'] as int,
    saldoResultante: json['saldo_resultante'] as int,
    negativo: json['negativo'] as bool,
  );

  /// Igual que la API: los disponibles se redondean hacia abajo (8.64 -> 8; -6.36 -> -7) para que saldo − solicitud cuadre.
  factory AvisoSaldo.calcular(num disponibles, int diasSolicitados) {
    final actual = disponibles.floor();
    final resultante = actual - diasSolicitados;
    return AvisoSaldo(
      saldoActual: actual,
      diasSolicitados: diasSolicitados,
      saldoResultante: resultante,
      negativo: resultante < 0,
    );
  }

  /// Único lugar de la app con la frase de la advertencia.
  String get texto {
    final resultante = saldoResultante < 0 ? '−${-saldoResultante}' : '$saldoResultante';
    final actual = saldoActual < 0 ? '−${-saldoActual}' : '$saldoActual';
    return 'Saldo actual: $actual. Solicita: $diasSolicitados. Quedaría en $resultante.';
  }
}

/// Los cuatro números del saldo. Los decimales se guardan como texto para no perder precisión.
class SaldoDias {
  final String acumulados;
  final String tomados;
  final String enTramite;
  final String ajustes;
  final String disponibles;
  final int disponiblesEnteros;

  const SaldoDias({
    required this.acumulados,
    required this.tomados,
    required this.enTramite,
    required this.ajustes,
    required this.disponibles,
    required this.disponiblesEnteros,
  });

  /// La API manda texto ("8.64"); `toString` también acepta un número por si cambia el formato.
  factory SaldoDias.fromJson(Map<String, dynamic> json) => SaldoDias(
    acumulados: json['acumulados'].toString(),
    tomados: json['tomados'].toString(),
    enTramite: json['en_tramite'].toString(),
    ajustes: json['ajustes'].toString(),
    disponibles: json['disponibles'].toString(),
    disponiblesEnteros: json['disponibles_enteros'] as int,
  );

  bool get hayAjustes => (double.tryParse(ajustes) ?? 0) != 0;

  bool get esNegativo => (double.tryParse(disponibles) ?? 0) < 0;
}

/// Un ajuste manual de RRHH, ya con el nombre de quien lo registró.
class AjusteSaldo {
  final int id;
  final String dias;
  final String motivo;
  final String registradoPor;

  /// Fecha en UTC (la API la manda sin zona).
  final DateTime creadoEn;

  const AjusteSaldo({
    required this.id,
    required this.dias,
    required this.motivo,
    required this.registradoPor,
    required this.creadoEn,
  });

  factory AjusteSaldo.fromJson(Map<String, dynamic> json) => AjusteSaldo(
    id: json['id'] as int,
    dias: json['dias'].toString(),
    motivo: json['motivo'] as String,
    registradoPor: json['registrado_por'] as String,
    creadoEn: DateTime.parse('${json['creado_en']}Z'),
  );

  /// Fecha en hora de Panamá (UTC−5 fijo) como "DD/MM/AAAA".
  String get textoDeFecha => fechaParaPersonas(creadoEn.subtract(const Duration(hours: 5)));
}

/// Saldo de una persona con su fecha de ingreso y el historial de ajustes (el más reciente primero).
class DetalleSaldo {
  /// `null` si RRHH aún no registra la fecha de ingreso.
  final DateTime? fechaIngreso;
  final SaldoDias saldo;
  final List<AjusteSaldo> ajustes;

  const DetalleSaldo({required this.fechaIngreso, required this.saldo, required this.ajustes});

  factory DetalleSaldo.fromJson(Map<String, dynamic> json) => DetalleSaldo(
    fechaIngreso: json['fecha_ingreso'] == null ? null : DateTime.parse(json['fecha_ingreso'] as String),
    saldo: SaldoDias.fromJson(json['saldo'] as Map<String, dynamic>),
    ajustes: (json['ajustes'] as List<dynamic>).map((a) => AjusteSaldo.fromJson(a as Map<String, dynamic>)).toList(),
  );
}

class SaldoApi {
  final ClienteApi _api;

  SaldoApi(this._api);

  /// Saldo de quien tiene la sesión.
  Future<DetalleSaldo> mio() async => DetalleSaldo.fromJson(await _api.get('/saldo/mio') as Map<String, dynamic>);
}

/// Punto único para obtener la API de saldo; las pruebas sustituyen el cliente de red por debajo.
final saldoApiProvider = Provider<SaldoApi>((ref) => SaldoApi(ref.watch(clienteApiProvider)));
