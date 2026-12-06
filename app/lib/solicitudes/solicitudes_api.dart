// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/solicitudes` y entrega objetos
// `Solicitud` y `Disponibilidad` en vez de JSON suelto, para que las pantallas no conozcan las rutas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';
import '../saldo/saldo_api.dart';

/// Tipo de solicitud (como lo envía la API) -> texto en español.
const etiquetasDeTipoSolicitud = {
  'vacaciones': 'Vacaciones',
  'permiso_dia': 'Permiso de día',
  'permiso_horas': 'Permiso por horas',
};

/// Estado de una solicitud (como lo envía la API) -> texto en español.
const etiquetasDeEstadoSolicitud = {
  'pendiente_supervisor': 'Pendiente del supervisor',
  'pendiente_rrhh': 'Pendiente de RRHH',
  'aprobada': 'Aprobada',
  'rechazada': 'Rechazada',
  'devuelta': 'Devuelta',
  'cancelada': 'Cancelada',
};

/// Persona, departamento o tipo de permiso resumido: solo id y nombre.
class ResumenConNombre {
  final int id;
  final String nombre;

  const ResumenConNombre({required this.id, required this.nombre});

  /// La persona trae su nombre en `nombre_completo`; los demás en `nombre`.
  factory ResumenConNombre.fromJson(Map<String, dynamic> json) =>
      ResumenConNombre(id: json['id'] as int, nombre: (json['nombre_completo'] ?? json['nombre']) as String);
}

/// Aviso de la bandeja de RRHH: si se aprueba, ese día o franja habrá `personas` ausentes.
class AvisoTotal {
  final DateTime fecha;

  /// "HH:MM", o `null` si es un día completo.
  final String? franja;
  final int personas;

  const AvisoTotal({required this.fecha, required this.franja, required this.personas});

  factory AvisoTotal.fromJson(Map<String, dynamic> json) => AvisoTotal(
    fecha: DateTime.parse(json['fecha'] as String),
    franja: json['franja'] as String?,
    personas: json['personas'] as int,
  );

  /// "3 personas fuera el 03/03/2027", con " a las HH:MM" si el aviso es de una franja.
  String get texto {
    final cuantas = personas == 1 ? '1 persona fuera' : '$personas personas fuera';
    final cuando = franja == null ? '' : ' a las $franja';
    return '$cuantas el ${fechaParaPersonas(fecha)}$cuando';
  }
}

/// Solicitud de vacaciones o permiso tal como la envía la API. `ordenDeLlegada`, `avisoTotal` y `avisoSaldo` solo vienen en la bandeja.
class Solicitud {
  final int id;
  final ResumenConNombre solicitante;
  final ResumenConNombre departamento;
  final String tipo;
  final ResumenConNombre? tipoPermiso;
  final DateTime fechaInicio;
  final DateTime fechaFin;
  final String? horaInicio;
  final String? horaFin;
  final String? comentario;
  final String estado;
  final bool? conGoce;
  final String? motivoRechazo;
  final String? mensajeDevolucion;
  final int diasDeCupo;

  /// Decimal en texto (por ejemplo "1.5"); solo en permisos por horas.
  final String? horas;

  /// Fecha de envío en UTC (la API la manda sin zona).
  final DateTime enviadaEn;
  final int? ordenDeLlegada;
  final AvisoTotal? avisoTotal;

  /// Solo en vacaciones de la bandeja: lo que quedaría del saldo si se aprueba.
  final AvisoSaldo? avisoSaldo;

  const Solicitud({
    required this.id,
    required this.solicitante,
    required this.departamento,
    required this.tipo,
    required this.tipoPermiso,
    required this.fechaInicio,
    required this.fechaFin,
    required this.horaInicio,
    required this.horaFin,
    required this.comentario,
    required this.estado,
    required this.conGoce,
    required this.motivoRechazo,
    required this.mensajeDevolucion,
    required this.diasDeCupo,
    required this.horas,
    required this.enviadaEn,
    this.ordenDeLlegada,
    this.avisoTotal,
    this.avisoSaldo,
  });

  factory Solicitud.fromJson(Map<String, dynamic> json) => Solicitud(
    id: json['id'] as int,
    solicitante: ResumenConNombre.fromJson(json['solicitante'] as Map<String, dynamic>),
    departamento: ResumenConNombre.fromJson(json['departamento'] as Map<String, dynamic>),
    tipo: json['tipo'] as String,
    tipoPermiso: json['tipo_permiso'] == null
        ? null
        : ResumenConNombre.fromJson(json['tipo_permiso'] as Map<String, dynamic>),
    fechaInicio: DateTime.parse(json['fecha_inicio'] as String),
    fechaFin: DateTime.parse(json['fecha_fin'] as String),
    horaInicio: json['hora_inicio'] as String?,
    horaFin: json['hora_fin'] as String?,
    comentario: json['comentario'] as String?,
    estado: json['estado'] as String,
    conGoce: json['con_goce'] as bool?,
    motivoRechazo: json['motivo_rechazo'] as String?,
    mensajeDevolucion: json['mensaje_devolucion'] as String?,
    diasDeCupo: json['dias_de_cupo'] as int,
    horas: json['horas']?.toString(),
    enviadaEn: DateTime.parse('${json['enviada_en']}Z'),
    ordenDeLlegada: json['orden_de_llegada'] as int?,
    avisoTotal: json['aviso_total'] == null ? null : AvisoTotal.fromJson(json['aviso_total'] as Map<String, dynamic>),
    avisoSaldo: json['aviso_saldo'] == null ? null : AvisoSaldo.fromJson(json['aviso_saldo'] as Map<String, dynamic>),
  );

  /// Fecha de envío en hora de Panamá (UTC−5 fijo, sin horario de verano) como "DD/MM/AAAA HH:MM".
  String get textoDeEnvio => fechaHoraPanama(enviadaEn);

  /// Fechas como se muestran: "DD/MM/AAAA", "DD/MM/AAAA – DD/MM/AAAA" o, en permisos por horas, "DD/MM/AAAA HH:MM–HH:MM"
  /// (de varios días: "DD/MM/AAAA al DD/MM/AAAA, HH:MM–HH:MM").
  String get textoDeFechas {
    final inicio = fechaParaPersonas(fechaInicio);
    if (tipo == 'permiso_horas') {
      if (fechaInicio == fechaFin) return '$inicio $horaInicio–$horaFin';
      return '$inicio al ${fechaParaPersonas(fechaFin)}, $horaInicio–$horaFin';
    }
    if (fechaInicio == fechaFin) return inicio;
    return '$inicio – ${fechaParaPersonas(fechaFin)}';
  }
}

/// Estado de un día para quien va a pedir: si se trabaja, si es feriado y si ya no tiene cupo.
class DiaDisponible {
  final DateTime fecha;
  final bool laborable;
  final bool feriado;
  final bool lleno;
  final String? horaEntrada;
  final String? horaSalida;

  const DiaDisponible({
    required this.fecha,
    required this.laborable,
    required this.feriado,
    required this.lleno,
    required this.horaEntrada,
    required this.horaSalida,
  });

  factory DiaDisponible.fromJson(Map<String, dynamic> json) => DiaDisponible(
    fecha: DateTime.parse(json['fecha'] as String),
    laborable: json['laborable'] as bool,
    feriado: json['feriado'] as bool,
    lleno: json['lleno'] as bool,
    horaEntrada: json['hora_entrada'] as String?,
    horaSalida: json['hora_salida'] as String?,
  );
}

/// Disponibilidad del departamento de quien consulta: días del rango y franjas de 30 minutos ya llenas.
class Disponibilidad {
  final List<DiaDisponible> dias;

  /// Franjas llenas como "AAAA-MM-DD HH:MM".
  final Set<String> franjasLlenas;

  Disponibilidad({required this.dias, this.franjasLlenas = const {}});

  factory Disponibilidad.fromJson(Map<String, dynamic> json) => Disponibilidad(
    dias: (json['dias'] as List<dynamic>).map((d) => DiaDisponible.fromJson(d as Map<String, dynamic>)).toList(),
    franjasLlenas: {
      for (final franja in json['franjas_llenas'] as List<dynamic>)
        '${(franja as Map<String, dynamic>)['fecha']} ${franja['inicio']}',
    },
  );

  /// Datos del día, o `null` si queda fuera del rango consultado.
  DiaDisponible? dia(DateTime fecha) {
    for (final dia in dias) {
      if (dia.fecha.year == fecha.year && dia.fecha.month == fecha.month && dia.fecha.day == fecha.day) return dia;
    }
    return null;
  }

  /// Si el día se puede elegir al pedir `tipo`: las vacaciones solo excluyen los días llenos; el permiso de día
  /// excluye también no laborables y feriados; el permiso por horas ignora el cupo de día (sus franjas llenas se
  /// avisan al elegir las horas) y excluye solo no laborables y feriados.
  bool seleccionable(DateTime dia, String tipo) {
    final datos = this.dia(dia);
    if (datos == null) return true;
    if (datos.lleno && tipo != 'permiso_horas') return false;
    if (tipo == 'vacaciones') return true;
    return datos.laborable && !datos.feriado;
  }

  /// Si la franja de 30 minutos que empieza a `inicio` ("HH:MM") de ese día ya alcanzó el límite.
  bool franjaLlena(DateTime fecha, String inicio) => franjasLlenas.contains('${fechaParaApi(fecha)} $inicio');
}

class SolicitudesApi {
  final ClienteApi _api;

  SolicitudesApi(this._api);

  List<Solicitud> _lista(dynamic json) =>
      (json as List<dynamic>).map((s) => Solicitud.fromJson(s as Map<String, dynamic>)).toList();

  /// Solicitudes de quien tiene la sesión.
  Future<List<Solicitud>> mias() async => _lista(await _api.get('/solicitudes/mias'));

  /// Días y franjas llenas del departamento entre dos fechas.
  Future<Disponibilidad> disponibilidad(DateTime desde, DateTime hasta) async {
    final json = await _api.get(
      '/solicitudes/disponibilidad?desde=${fechaParaApi(desde)}&hasta=${fechaParaApi(hasta)}',
    );
    return Disponibilidad.fromJson(json as Map<String, dynamic>);
  }

  Future<void> crear(Map<String, Object?> cuerpo) => _api.post('/solicitudes', cuerpo);

  /// Corrige y vuelve a enviar una solicitud devuelta.
  Future<void> reenviar(int id, Map<String, Object?> cuerpo) => _api.put('/solicitudes/$id', cuerpo);

  /// La API no pide cuerpo al cancelar.
  Future<void> cancelar(int id) => _api.post('/solicitudes/$id/cancelar');

  Future<List<Solicitud>> bandejaSupervisor() async => _lista(await _api.get('/solicitudes/bandeja-supervisor'));

  Future<List<Solicitud>> bandejaRrhh() async => _lista(await _api.get('/solicitudes/bandeja-rrhh'));

  /// La API exige cuerpo JSON aunque vaya vacío; `con_goce` solo se envía si se indica.
  Future<void> aprobarSupervisor(int id, {bool? conGoce}) =>
      _api.post('/solicitudes/$id/aprobar-supervisor', {'con_goce': ?conGoce});

  Future<void> aprobarRrhh(int id, {bool? conGoce}) =>
      _api.post('/solicitudes/$id/aprobar-rrhh', {'con_goce': ?conGoce});

  Future<void> rechazar(int id, String motivo) => _api.post('/solicitudes/$id/rechazar', {'motivo': motivo});
}

/// Punto único para obtener la API de solicitudes; las pruebas sustituyen el cliente de red por debajo.
final solicitudesApiProvider = Provider<SolicitudesApi>((ref) => SolicitudesApi(ref.watch(clienteApiProvider)));
