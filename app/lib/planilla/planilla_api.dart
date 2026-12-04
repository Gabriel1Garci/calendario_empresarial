// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/planillas` y `/api/catalogos/planilla` y entrega
// objetos en vez de JSON suelto. Los montos y porcentajes llegan como texto y se conservan así: nunca pasan por `double`.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

String? _texto(Object? valor) => valor?.toString();

/// Clase de una línea (como la envía la API), en el orden de las columnas del CSV, con su título en español.
const titulosDeClase = {
  'salario_ordinario': 'Salario ordinario',
  'vacaciones': 'Vacaciones',
  'horas_extra': 'Horas extra',
  'bonos': 'Bonos',
  'ajuste_ingreso': 'Ajustes a favor',
  'ajuste_descuento': 'Ajustes en contra',
  'ausencia': 'Ausencias',
  'tardanza': 'Tardanzas',
  'permiso_horas': 'Permisos por horas',
  'permiso_dia': 'Permisos por días',
  'css': 'CSS',
  'seguro_educativo': 'Seguro educativo',
  'isr': 'ISR',
  'decimo': 'XIII mes',
};

/// "B/. 440.00": el monto tal cual lo envió la API, con el prefijo de la moneda.
String dinero(String monto) => 'B/. $monto';

/// Persona con su nombre, como aparece en listas y avisos.
class PersonaResumen {
  final int id;
  final String nombreCompleto;

  const PersonaResumen({required this.id, required this.nombreCompleto});

  factory PersonaResumen.fromJson(Map<String, dynamic> json) =>
      PersonaResumen(id: json['id'] as int, nombreCompleto: json['nombre_completo'] as String);

  static List<PersonaResumen> lista(Object? json) => [
    for (final p in (json as List<dynamic>? ?? const [])) PersonaResumen.fromJson(p as Map<String, dynamic>),
  ];
}

/// Datos básicos de una planilla (quincena o XIII mes) para listas y encabezados.
class PlanillaResumen {
  final int id;

  /// `quincena` o `decimo`.
  final String tipo;
  final String etiqueta;
  final String inicio;
  final String fin;

  /// `borrador` o `cerrada`.
  final String estado;

  const PlanillaResumen({
    required this.id,
    required this.tipo,
    required this.etiqueta,
    required this.inicio,
    required this.fin,
    required this.estado,
  });

  factory PlanillaResumen.fromJson(Map<String, dynamic> json) => PlanillaResumen(
    id: json['id'] as int,
    tipo: json['tipo'] as String,
    etiqueta: json['etiqueta'] as String,
    inicio: json['inicio'] as String,
    fin: json['fin'] as String,
    estado: json['estado'] as String,
  );

  bool get cerrada => estado == 'cerrada';
}

/// Una fila de la tabla de la planilla.
/// Una fila de la tabla de la planilla, con montos como texto.
class ReciboResumen {
  final PersonaResumen persona;
  final String cedula;
  final String? departamento;
  final String? salarioMensual;
  final String diasPagables;

  /// Clase de línea -> monto; solo las clases que la persona tiene.
  final Map<String, String> conceptos;
  final String totalIngresos;
  final String totalDescuentos;
  final String deducciones;
  final String neto;
  final List<String> advertencias;

  const ReciboResumen({
    required this.persona,
    required this.cedula,
    required this.departamento,
    required this.salarioMensual,
    required this.diasPagables,
    required this.conceptos,
    required this.totalIngresos,
    required this.totalDescuentos,
    required this.deducciones,
    required this.neto,
    required this.advertencias,
  });

  factory ReciboResumen.fromJson(Map<String, dynamic> json) {
    final persona = json['persona'] as Map<String, dynamic>;
    return ReciboResumen(
      persona: PersonaResumen.fromJson(persona),
      cedula: persona['cedula'] as String,
      departamento: json['departamento'] as String?,
      salarioMensual: _texto(json['salario_mensual']),
      diasPagables: _texto(json['dias_pagables'])!,
      conceptos: {for (final e in (json['conceptos'] as Map<String, dynamic>).entries) e.key: e.value.toString()},
      totalIngresos: _texto(json['total_ingresos'])!,
      totalDescuentos: _texto(json['total_descuentos'])!,
      deducciones: _texto(json['deducciones'])!,
      neto: _texto(json['neto'])!,
      advertencias: [for (final a in json['advertencias'] as List<dynamic>) a as String],
    );
  }
}

/// Totales de la planilla completa.
class TotalesPlanilla {
  final String ingresos;
  final String descuentos;
  final String deducciones;
  final String neto;

  const TotalesPlanilla({
    required this.ingresos,
    required this.descuentos,
    required this.deducciones,
    required this.neto,
  });

  factory TotalesPlanilla.fromJson(Map<String, dynamic> json) => TotalesPlanilla(
    ingresos: _texto(json['ingresos'])!,
    descuentos: _texto(json['descuentos'])!,
    deducciones: _texto(json['deducciones'])!,
    neto: _texto(json['neto'])!,
  );
}

/// Avisos de la planilla: quién no tiene salario, departamento o queda con neto negativo.
class AvisosPlanilla {
  final List<PersonaResumen> sinSalario;
  final List<PersonaResumen> sinDepartamento;
  final List<PersonaResumen> netoNegativo;
  final List<String> quincenasSinCerrar;

  const AvisosPlanilla({
    required this.sinSalario,
    required this.sinDepartamento,
    required this.netoNegativo,
    required this.quincenasSinCerrar,
  });

  factory AvisosPlanilla.fromJson(Map<String, dynamic> json) => AvisosPlanilla(
    sinSalario: PersonaResumen.lista(json['sin_salario']),
    sinDepartamento: PersonaResumen.lista(json['sin_departamento']),
    netoNegativo: PersonaResumen.lista(json['neto_negativo']),
    quincenasSinCerrar: [for (final q in (json['quincenas_sin_cerrar'] as List<dynamic>? ?? const [])) q as String],
  );

  bool get hayAvisos => sinSalario.isNotEmpty || sinDepartamento.isNotEmpty || netoNegativo.isNotEmpty;
}

/// Una planilla con sus totales, avisos y una fila por persona.
class PlanillaDetalle {
  final PlanillaResumen resumen;
  final TotalesPlanilla totales;
  final AvisosPlanilla avisos;
  final List<ReciboResumen> recibos;

  const PlanillaDetalle({required this.resumen, required this.totales, required this.avisos, required this.recibos});

  factory PlanillaDetalle.fromJson(Map<String, dynamic> json) => PlanillaDetalle(
    resumen: PlanillaResumen.fromJson(json),
    totales: TotalesPlanilla.fromJson(json['totales'] as Map<String, dynamic>),
    avisos: AvisosPlanilla.fromJson(json['avisos'] as Map<String, dynamic>),
    recibos: [for (final r in json['recibos'] as List<dynamic>) ReciboResumen.fromJson(r as Map<String, dynamic>)],
  );

  int get id => resumen.id;
  String get etiqueta => resumen.etiqueta;
  String get estado => resumen.estado;
  bool get cerrada => resumen.cerrada;
}

/// Un registro que originó una línea (solicitud, incidencia o tramo de horas extra).
class OrigenRegistro {
  final String tipoRegistro;
  final int registroId;
  final DateTime fecha;
  final bool conEfecto;

  const OrigenRegistro({
    required this.tipoRegistro,
    required this.registroId,
    required this.fecha,
    required this.conEfecto,
  });

  factory OrigenRegistro.fromJson(Map<String, dynamic> json) => OrigenRegistro(
    tipoRegistro: json['tipo_registro'] as String,
    registroId: json['registro_id'] as int,
    fecha: DateTime.parse(json['fecha'] as String),
    conEfecto: json['con_efecto'] as bool,
  );
}

/// Una línea del recibo (ingreso, descuento o deducción) con los registros que la originaron.
class LineaRecibo {
  final String clase;

  /// `ingreso`, `descuento` o `deduccion`.
  final String tipo;
  final String concepto;
  final String? cantidad;
  final String monto;

  /// En un ajuste: etiqueta de la quincena original.
  final String? quincenaOrigen;
  final int cantidadRegistros;
  final List<OrigenRegistro> registros;

  /// Bonos: `[{concepto, monto}]`; XIII mes: `[{quincena, monto, estimado}]`; en las demás, lista vacía.
  final List<Map<String, dynamic>>? detalle;

  const LineaRecibo({
    required this.clase,
    required this.tipo,
    required this.concepto,
    required this.cantidad,
    required this.monto,
    required this.quincenaOrigen,
    required this.cantidadRegistros,
    required this.registros,
    this.detalle,
  });

  factory LineaRecibo.fromJson(Map<String, dynamic> json) {
    final origenes = json['origenes'] as Map<String, dynamic>?;
    return LineaRecibo(
      clase: json['clase'] as String,
      tipo: json['tipo'] as String,
      concepto: json['concepto'] as String,
      cantidad: _texto(json['cantidad']),
      monto: _texto(json['monto'])!,
      quincenaOrigen: json['quincena_origen'] as String?,
      cantidadRegistros: origenes?['cantidad_registros'] as int? ?? 0,
      registros: [
        for (final r in (origenes?['registros'] as List<dynamic>? ?? const []))
          OrigenRegistro.fromJson(r as Map<String, dynamic>),
      ],
      detalle: [for (final d in (json['detalle'] as List<dynamic>? ?? const [])) d as Map<String, dynamic>],
    );
  }
}

/// Un bono agregado por RRHH a una persona en una planilla en borrador.
class Bono {
  final int id;
  final String concepto;
  final String monto;

  const Bono({required this.id, required this.concepto, required this.monto});

  factory Bono.fromJson(Map<String, dynamic> json) =>
      Bono(id: json['id'] as int, concepto: json['concepto'] as String, monto: _texto(json['monto'])!);
}

/// El detalle de una persona en una planilla (el "Recibo" de la API).
class ReciboPlanilla {
  final PlanillaResumen planilla;
  final String empresaNombre;
  final String empresaRuc;
  final String nombreCompleto;
  final String cedula;
  final String? departamento;
  final String? fechaIngreso;
  final String? salarioMensual;
  final String? tipoJornada;
  final String diasPagables;
  final List<LineaRecibo> lineas;
  final List<Bono> bonos;
  final String totalIngresos;
  final String totalDescuentos;
  final String baseGravable;
  final String css;
  final String seguroEducativo;
  final String isr;
  final String neto;

  /// Días de vacaciones al cierre; `null` mientras la planilla es borrador.
  final String? saldoVacaciones;
  final List<String> advertencias;

  const ReciboPlanilla({
    required this.planilla,
    required this.empresaNombre,
    required this.empresaRuc,
    required this.nombreCompleto,
    required this.cedula,
    required this.departamento,
    required this.fechaIngreso,
    required this.salarioMensual,
    required this.tipoJornada,
    required this.diasPagables,
    required this.lineas,
    required this.bonos,
    required this.totalIngresos,
    required this.totalDescuentos,
    required this.baseGravable,
    required this.css,
    required this.seguroEducativo,
    required this.isr,
    required this.neto,
    required this.saldoVacaciones,
    required this.advertencias,
  });

  factory ReciboPlanilla.fromJson(Map<String, dynamic> json) {
    final persona = json['persona'] as Map<String, dynamic>;
    final empresa = json['empresa'] as Map<String, dynamic>;
    return ReciboPlanilla(
      planilla: PlanillaResumen.fromJson(json['planilla'] as Map<String, dynamic>),
      empresaNombre: empresa['nombre'] as String,
      empresaRuc: empresa['ruc'] as String,
      fechaIngreso: persona['fecha_ingreso'] as String?,
      nombreCompleto: persona['nombre_completo'] as String,
      cedula: persona['cedula'] as String,
      departamento: persona['departamento'] as String?,
      salarioMensual: _texto(json['salario_mensual']),
      tipoJornada: json['tipo_jornada'] as String?,
      diasPagables: _texto(json['dias_pagables'])!,
      lineas: [for (final l in json['lineas'] as List<dynamic>) LineaRecibo.fromJson(l as Map<String, dynamic>)],
      bonos: [for (final b in json['bonos'] as List<dynamic>) Bono.fromJson(b as Map<String, dynamic>)],
      totalIngresos: _texto(json['total_ingresos'])!,
      totalDescuentos: _texto(json['total_descuentos'])!,
      baseGravable: _texto(json['base_gravable'])!,
      css: _texto(json['css'])!,
      seguroEducativo: _texto(json['seguro_educativo'])!,
      isr: _texto(json['isr'])!,
      neto: _texto(json['neto'])!,
      saldoVacaciones: _texto(json['saldo_vacaciones']),
      advertencias: [for (final a in json['advertencias'] as List<dynamic>) a as String],
    );
  }
}

/// Un tramo de la tabla del ISR; `hasta` es `null` en el último (sin límite). Todo como texto.
class TramoIsr {
  final String desde;
  final String? hasta;
  final String base;
  final String porcentaje;

  const TramoIsr({required this.desde, required this.hasta, required this.base, required this.porcentaje});

  factory TramoIsr.fromJson(Map<String, dynamic> json) => TramoIsr(
    desde: _texto(json['desde'])!,
    hasta: _texto(json['hasta']),
    base: _texto(json['base'])!,
    porcentaje: _texto(json['porcentaje'])!,
  );

  Map<String, Object?> toJson() => {'desde': desde, 'hasta': hasta, 'base': base, 'porcentaje': porcentaje};
}

/// Parámetros de la planilla. Los porcentajes son fracciones ("0.0975" = 9.75 %).
class ConfiguracionPlanilla {
  /// Se reenvían tal cual: la pantalla no los edita (salen del horario de cada persona).
  final String diasPorMes;
  final String diasPorQuincena;
  final String porcentajeCss;
  final String porcentajeSeguroEducativo;
  final String mesesProyeccionIsr;
  final String quincenasPorAnio;
  final List<TramoIsr> tablaIsr;
  final String porcentajeCssDecimo;
  final String porcentajeSeguroEducativoDecimo;
  final String porcentajeIsrDecimo;
  final String empresaNombre;
  final String empresaRuc;

  const ConfiguracionPlanilla({
    required this.diasPorMes,
    required this.diasPorQuincena,
    required this.porcentajeCss,
    required this.porcentajeSeguroEducativo,
    required this.mesesProyeccionIsr,
    required this.quincenasPorAnio,
    required this.tablaIsr,
    required this.porcentajeCssDecimo,
    required this.porcentajeSeguroEducativoDecimo,
    required this.porcentajeIsrDecimo,
    required this.empresaNombre,
    required this.empresaRuc,
  });

  factory ConfiguracionPlanilla.fromJson(Map<String, dynamic> json) => ConfiguracionPlanilla(
    diasPorMes: _texto(json['dias_por_mes'])!,
    diasPorQuincena: _texto(json['dias_por_quincena'])!,
    porcentajeCss: _texto(json['porcentaje_css'])!,
    porcentajeSeguroEducativo: _texto(json['porcentaje_seguro_educativo'])!,
    mesesProyeccionIsr: _texto(json['meses_proyeccion_isr'])!,
    quincenasPorAnio: _texto(json['quincenas_por_anio'])!,
    tablaIsr: [for (final t in json['tabla_isr'] as List<dynamic>) TramoIsr.fromJson(t as Map<String, dynamic>)],
    porcentajeCssDecimo: _texto(json['porcentaje_css_decimo'])!,
    porcentajeSeguroEducativoDecimo: _texto(json['porcentaje_seguro_educativo_decimo'])!,
    porcentajeIsrDecimo: _texto(json['porcentaje_isr_decimo'])!,
    empresaNombre: json['empresa_nombre'] as String,
    empresaRuc: json['empresa_ruc'] as String,
  );

  Map<String, Object?> toJson() => {
    'dias_por_mes': diasPorMes,
    'dias_por_quincena': diasPorQuincena,
    'porcentaje_css': porcentajeCss,
    'porcentaje_seguro_educativo': porcentajeSeguroEducativo,
    'meses_proyeccion_isr': mesesProyeccionIsr,
    'quincenas_por_anio': quincenasPorAnio,
    'tabla_isr': [for (final t in tablaIsr) t.toJson()],
    'porcentaje_css_decimo': porcentajeCssDecimo,
    'porcentaje_seguro_educativo_decimo': porcentajeSeguroEducativoDecimo,
    'porcentaje_isr_decimo': porcentajeIsrDecimo,
    'empresa_nombre': empresaNombre,
    'empresa_ruc': empresaRuc,
  };
}

/// Cliente de las rutas de planilla y de sus parámetros; entrega objetos en vez de JSON suelto.
class PlanillaApi {
  final ClienteApi _api;

  PlanillaApi(this._api);

  PlanillaDetalle _detalle(dynamic json) => PlanillaDetalle.fromJson(json as Map<String, dynamic>);

  ReciboPlanilla _recibo(dynamic json) => ReciboPlanilla.fromJson(json as Map<String, dynamic>);

  /// Planillas de un tipo (`quincena` o `decimo`), las más recientes primero.
  Future<List<PlanillaResumen>> listar(String tipo) async {
    final json = await _api.get('/planillas?tipo=$tipo') as List<dynamic>;
    return [for (final p in json) PlanillaResumen.fromJson(p as Map<String, dynamic>)];
  }

  /// `mitad` es `primera` o `segunda`.
  Future<PlanillaDetalle> generarQuincena(int anio, int mes, String mitad) async =>
      _detalle(await _api.post('/planillas/quincenas', {'anio': anio, 'mes': mes, 'mitad': mitad}));

  /// `partida` es 1, 2 o 3.
  Future<PlanillaDetalle> generarDecimo(int anio, int partida) async =>
      _detalle(await _api.post('/planillas/decimo', {'anio': anio, 'partida': partida}));

  /// Una planilla con todas sus filas.
  Future<PlanillaDetalle> detalle(int id) async => _detalle(await _api.get('/planillas/$id'));

  /// Vuelve a calcular el borrador con los datos actuales.
  Future<PlanillaDetalle> recalcular(int id) async => _detalle(await _api.post('/planillas/$id/recalcular'));

  /// Cierra la planilla: los montos quedan fijos.
  Future<PlanillaDetalle> cerrar(int id) async => _detalle(await _api.post('/planillas/$id/cerrar'));

  /// El detalle de una persona en la planilla.
  Future<ReciboPlanilla> recibo(int id, int personaId) async =>
      _recibo(await _api.get('/planillas/$id/recibos/$personaId'));

  /// Agrega un bono a la persona y devuelve su recibo ya recalculado.
  Future<ReciboPlanilla> agregarBono(int id, int personaId, String concepto, String monto) async =>
      _recibo(await _api.post('/planillas/$id/bonos', {'persona_id': personaId, 'concepto': concepto, 'monto': monto}));

  /// Cambia concepto y monto de un bono; devuelve el recibo recalculado.
  Future<ReciboPlanilla> editarBono(int id, int bonoId, String concepto, String monto) async =>
      _recibo(await _api.put('/planillas/$id/bonos/$bonoId', {'concepto': concepto, 'monto': monto}));

  /// Quita un bono; devuelve el recibo recalculado.
  Future<ReciboPlanilla> quitarBono(int id, int bonoId) async =>
      _recibo(await _api.delete('/planillas/$id/bonos/$bonoId'));

  /// Los parámetros actuales de la planilla.
  Future<ConfiguracionPlanilla> parametros() async =>
      ConfiguracionPlanilla.fromJson(await _api.get('/catalogos/planilla') as Map<String, dynamic>);

  /// Guarda los parámetros y devuelve los valores que quedaron.
  Future<ConfiguracionPlanilla> guardarParametros(ConfiguracionPlanilla configuracion) async =>
      ConfiguracionPlanilla.fromJson(
        await _api.put('/catalogos/planilla', configuracion.toJson()) as Map<String, dynamic>,
      );
}

/// Punto único para obtener la API de planilla; las pruebas sustituyen el cliente de red por debajo.
final planillaApiProvider = Provider<PlanillaApi>((ref) => PlanillaApi(ref.watch(clienteApiProvider)));

/// Parámetros de la planilla (sección de Catálogos). `autoDispose` y sin reintentos automáticos.
final parametrosPlanillaProvider = FutureProvider.autoDispose<ConfiguracionPlanilla>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(planillaApiProvider).parametros();
}, retry: (_, _) => null);
