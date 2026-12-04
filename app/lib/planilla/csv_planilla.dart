// Función pura: arma el CSV de una planilla (quincena o XIII mes) para abrirlo en Excel.
// BOM al inicio (Excel lee bien las tildes), coma como separador y protección contra fórmulas en el texto.

import 'planilla_api.dart';

const _marcaUtf8 = '\uFEFF';
const _saltoDeLinea = '\r\n';

/// Un texto que empieza con estos caracteres se tomaría como fórmula en Excel; se le antepone `'`.
const _iniciosDeFormula = ['=', '+', '-', '@', '\t', '\r'];

/// Celda de texto: protegida contra fórmulas y entre comillas si lleva coma, comillas o salto de línea.
String _celdaDeTexto(String? texto) {
  if (texto == null || texto.isEmpty) return '';
  final seguro = _iniciosDeFormula.any(texto.startsWith) ? "'$texto" : texto;
  return _entreComillasSiHaceFalta(seguro);
}

/// Celda numérica: va tal cual (un monto negativo no es una fórmula).
String _celdaNumerica(String? numero) => numero ?? '';

String _entreComillasSiHaceFalta(String texto) =>
    texto.contains(RegExp('[",\r\n]')) ? '"${texto.replaceAll('"', '""')}"' : texto;

/// El CSV de la planilla como texto (BOM, coma, una fila por persona); lo guarda `GuardarArchivo`.
String csvDePlanilla(PlanillaDetalle planilla) {
  // Solo las clases que aparecen en alguna fila, en el orden fijo de `titulosDeClase`.
  final clases = [
    for (final clase in titulosDeClase.keys)
      if (planilla.recibos.any((r) => r.conceptos.containsKey(clase))) clase,
  ];
  final estado = planilla.cerrada ? 'Cerrada' : 'Borrador';
  final lineas = <String>[
    [
      'Cedula',
      'Nombre',
      'Departamento',
      'Salario',
      'Dias',
      for (final clase in clases) titulosDeClase[clase]!,
      'Ingresos',
      'Descuentos',
      'Deducciones',
      'Neto',
      'Estado',
      'Advertencias',
    ].join(','),
    for (final r in planilla.recibos)
      [
        _celdaDeTexto(r.cedula),
        _celdaDeTexto(r.persona.nombreCompleto),
        _celdaDeTexto(r.departamento),
        _celdaNumerica(r.salarioMensual),
        _celdaNumerica(r.diasPagables),
        for (final clase in clases) _celdaNumerica(r.conceptos[clase]),
        _celdaNumerica(r.totalIngresos),
        _celdaNumerica(r.totalDescuentos),
        _celdaNumerica(r.deducciones),
        _celdaNumerica(r.neto),
        _celdaDeTexto(estado),
        _celdaDeTexto(r.advertencias.join('; ')),
      ].join(','),
  ];
  return _marcaUtf8 + lineas.join(_saltoDeLinea) + _saltoDeLinea;
}
