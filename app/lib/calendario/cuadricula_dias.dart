// Widget de presentación (diseño): la rejilla de siete columnas Dom–Sáb que comparten el mes y la semana.
// Ancho mínimo de 700 px: en pantallas angostas la rejilla se desplaza en horizontal en vez de apretarse.

import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';

const _anchoMinimo = 700.0;
const _separacion = 8.0;
const _encabezados = ['Dom', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb'];

class CuadriculaDias extends StatelessWidget {
  /// Una lista de siete días por cada fila.
  final List<List<DateTime>> semanas;
  final Widget Function(DateTime dia) construirCelda;

  /// Alto de cada fila. Con `crece` es solo el mínimo y la fila se estira al contenido más alto.
  final double alto;
  final bool crece;

  const CuadriculaDias({
    super.key,
    required this.semanas,
    required this.construirCelda,
    required this.alto,
    this.crece = false,
  });

  Widget _fila(List<DateTime> semana) {
    final celdas = <Widget>[];
    for (final dia in semana) {
      if (celdas.isNotEmpty) celdas.add(const SizedBox(width: _separacion));
      celdas.add(Expanded(child: construirCelda(dia)));
    }
    if (!crece) {
      return SizedBox(
        height: alto,
        child: Row(children: celdas),
      );
    }
    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: alto),
      child: IntrinsicHeight(
        child: Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: celdas),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final estiloEncabezado = Theme.of(context).textTheme.labelMedium!
        .copyWith(color: colorNeutroOscuro, fontWeight: FontWeight.w700);
    return LayoutBuilder(
      builder: (context, restricciones) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: SizedBox(
          width: math.max(restricciones.maxWidth, _anchoMinimo),
          child: Column(
            children: [
              Row(
                children: [
                  for (var i = 0; i < _encabezados.length; i++) ...[
                    if (i > 0) const SizedBox(width: _separacion),
                    Expanded(
                      child: Center(child: Text(_encabezados[i], style: estiloEncabezado)),
                    ),
                  ],
                ],
              ),
              for (final semana in semanas)
                Padding(
                  padding: const EdgeInsets.only(top: _separacion),
                  child: _fila(semana),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
