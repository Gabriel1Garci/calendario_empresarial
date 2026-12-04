// Patrón Modelo de presentación: convierte un `ReciboPlanilla` de la API en lo que se muestra (secciones, filas y
// textos ya armados). Lo comparten la pantalla (`VistaRecibo`) y el PDF, así los dos dicen lo mismo y se prueba aquí.
// Los montos son texto: la única suma (`sumarMontos`) trabaja en centavos enteros, nunca con `double`.

import '../feriados/feriados_api.dart';
import '../planilla/planilla_api.dart';

/// Pie del recibo del XIII mes cuando alguna quincena es estimada.
const notaDeEstimado =
    'Las quincenas marcadas como estimado son anteriores al uso de Gestio y se calculan como salario/2 desde la '
    'fecha de ingreso.';

/// Suma montos de texto ("0.10", "1234.5") en centavos enteros; `null` si alguno no es un monto válido.
String? sumarMontos(Iterable<String> montos) {
  var centavos = 0;
  for (final monto in montos) {
    final partes = RegExp(r'^(-?)(\d+)(?:\.(\d{1,2}))?$').firstMatch(monto);
    if (partes == null) return null;
    final valor = int.parse(partes.group(2)!) * 100 + int.parse((partes.group(3) ?? '').padRight(2, '0'));
    centavos += partes.group(1) == '-' ? -valor : valor;
  }
  final signo = centavos < 0 ? '-' : '';
  final absoluto = centavos.abs();
  return '$signo${absoluto ~/ 100}.${(absoluto % 100).toString().padLeft(2, '0')}';
}

/// Una fila de concepto y monto; `notas` y `subfilas` cuelgan debajo (origen del ajuste, bonos uno a uno).
class FilaMonto {
  final String concepto;
  final String monto;
  final String? nota;
  final List<FilaMonto> subfilas;

  const FilaMonto(this.concepto, this.monto, {this.nota, this.subfilas = const []});
}

/// Una quincena del XIII mes con su devengado; `estimado` si es anterior al uso de Gestio.
class QuincenaDecimo {
  final String quincena;
  final String monto;
  final bool estimado;

  const QuincenaDecimo({required this.quincena, required this.monto, required this.estimado});
}

/// Lo que dice un recibo (quincena o XIII mes), listo para dibujarse en pantalla o en el PDF.
class ModeloRecibo {
  final String empresa;
  final String? ruc;
  final String titulo;
  final String periodo;
  final String persona;
  final List<String> datosDePersona;
  final List<FilaMonto> ingresos;
  final String totalIngresos;
  final List<FilaMonto> descuentos;
  final String totalDescuentos;
  final List<FilaMonto> deducciones;
  final String? totalDeducciones;

  /// Solo en el XIII mes: las quincenas, la fórmula y la nota de estimadas (si hay).
  final List<QuincenaDecimo>? quincenasDecimo;
  final String? formulaDecimo;
  final String? notaEstimado;
  final String neto;
  final String? saldoVacaciones;
  final bool esDecimo;

  const ModeloRecibo({
    required this.empresa,
    required this.ruc,
    required this.titulo,
    required this.periodo,
    required this.persona,
    required this.datosDePersona,
    required this.ingresos,
    required this.totalIngresos,
    required this.descuentos,
    required this.totalDescuentos,
    required this.deducciones,
    required this.totalDeducciones,
    required this.quincenasDecimo,
    required this.formulaDecimo,
    required this.notaEstimado,
    required this.neto,
    required this.saldoVacaciones,
    required this.esDecimo,
  });

  /// Arma el modelo a partir del recibo tal como lo entrega la API.
  factory ModeloRecibo.desde(ReciboPlanilla r) {
    final esDecimo = r.planilla.tipo == 'decimo';
    final lineaDecimo = r.lineas.where((l) => l.clase == 'decimo').firstOrNull;
    final quincenas = esDecimo
        ? [
            for (final d in lineaDecimo?.detalle ?? const <Map<String, dynamic>>[])
              QuincenaDecimo(
                quincena: d['quincena'].toString(),
                monto: d['monto'].toString(),
                estimado: d['estimado'] == true,
              ),
          ]
        : null;
    final totalDevengado = quincenas == null ? null : sumarMontos([for (final q in quincenas) q.monto]);
    final deducciones = [
      for (final l in r.lineas)
        if (l.tipo == 'deduccion') _fila(l),
    ];
    final fechaIngreso = r.fechaIngreso == null ? null : DateTime.tryParse(r.fechaIngreso!);
    return ModeloRecibo(
      empresa: r.empresaNombre,
      ruc: r.empresaRuc.isEmpty ? null : 'RUC ${r.empresaRuc}',
      titulo: esDecimo ? 'Recibo de XIII mes' : 'Recibo de pago',
      periodo: r.planilla.etiqueta,
      persona: r.nombreCompleto,
      datosDePersona: [
        'Cédula ${r.cedula}',
        r.departamento ?? 'Sin departamento',
        if (fechaIngreso != null) 'Fecha de ingreso ${fechaParaPersonas(fechaIngreso)}',
        if (r.salarioMensual != null) 'Salario mensual ${dinero(r.salarioMensual!)}',
        if (r.tipoJornada != null) 'Jornada ${r.tipoJornada}',
        if (!esDecimo) 'Días pagables ${r.diasPagables}',
      ],
      ingresos: [
        for (final l in r.lineas)
          if (l.tipo == 'ingreso' && l.clase != 'decimo') _fila(l),
      ],
      totalIngresos: r.totalIngresos,
      descuentos: [
        for (final l in r.lineas)
          if (l.tipo == 'descuento') _fila(l),
      ],
      totalDescuentos: r.totalDescuentos,
      deducciones: deducciones,
      totalDeducciones: sumarMontos([for (final d in deducciones) d.monto]),
      quincenasDecimo: quincenas,
      formulaDecimo: totalDevengado == null || lineaDecimo == null
          ? null
          : 'XIII mes = ${dinero(totalDevengado)} ÷ 12 = ${dinero(lineaDecimo.monto)}',
      notaEstimado: quincenas != null && quincenas.any((q) => q.estimado) ? notaDeEstimado : null,
      neto: r.neto,
      saldoVacaciones: r.saldoVacaciones == null ? null : 'Saldo de vacaciones: ${r.saldoVacaciones} días',
      esDecimo: esDecimo,
    );
  }

  static FilaMonto _fila(LineaRecibo l) => FilaMonto(
    l.concepto,
    l.monto,
    nota: l.quincenaOrigen == null ? null : 'Ajuste de la quincena ${l.quincenaOrigen}',
    subfilas: l.clase == 'bonos'
        ? [
            for (final b in l.detalle ?? const <Map<String, dynamic>>[])
              FilaMonto(b['concepto'].toString(), b['monto'].toString()),
          ]
        : const [],
  );

  /// Todos los textos del recibo en el orden en que se dibujan; las pruebas buscan aquí.
  List<String> get textos {
    List<String> deFilas(List<FilaMonto> filas) => [
      for (final f in filas) ...[f.concepto, dinero(f.monto), if (f.nota != null) f.nota!, ...deFilas(f.subfilas)],
    ];
    return [
      empresa,
      ?ruc,
      titulo,
      periodo,
      persona,
      ...datosDePersona,
      if (quincenasDecimo != null) ...[
        'Devengado por quincena',
        for (final q in quincenasDecimo!) ...[q.quincena, dinero(q.monto), if (q.estimado) 'estimado'],
        ?formulaDecimo,
      ] else ...[
        'Ingresos',
        ...deFilas(ingresos),
        'Total ingresos',
        dinero(totalIngresos),
      ],
      if (descuentos.isNotEmpty) ...['Descuentos', ...deFilas(descuentos), 'Total descuentos', dinero(totalDescuentos)],
      'Deducciones de ley',
      ...deFilas(deducciones),
      if (totalDeducciones != null) ...['Total deducciones', dinero(totalDeducciones!)],
      'Neto a recibir',
      dinero(neto),
      ?saldoVacaciones,
      ?notaEstimado,
    ];
  }
}
