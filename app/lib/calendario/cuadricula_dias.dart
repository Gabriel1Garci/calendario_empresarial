// Widget de presentación (diseño): la rejilla de siete columnas Dom–Sáb que comparten el mes y la semana.
// Ancho mínimo de 700 px: en pantallas angostas la rejilla se desplaza en horizontal, con una barra siempre visible
// (con ratón no hay otra forma de moverla) y arrancando centrada en la columna indicada (la de hoy).

import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';
import 'calendario_con_detalle.dart';

const _separacion = 8.0;
const _encabezados = ['Dom', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb'];

/// Aire bajo la última fila cuando hay barra, para que no la tape.
const _aireParaLaBarra = 14.0;

class CuadriculaDias extends StatefulWidget {
  /// Una lista de siete días por cada fila.
  final List<List<DateTime>> semanas;
  final Widget Function(DateTime dia) construirCelda;

  /// Alto de cada fila. Con `crece` es solo el mínimo y la fila se estira al contenido más alto.
  final double alto;
  final bool crece;

  /// Columna (0 = domingo) que debe quedar a la vista al abrir en pantalla angosta; `null` si no hay ninguna.
  final int? columnaInicial;

  const CuadriculaDias({
    super.key,
    required this.semanas,
    required this.construirCelda,
    required this.alto,
    this.crece = false,
    this.columnaInicial,
  });

  @override
  State<CuadriculaDias> createState() => _EstadoCuadriculaDias();
}

class _EstadoCuadriculaDias extends State<CuadriculaDias> {
  final _controlador = ScrollController();

  // Medidas de la última construcción, para centrar la columna cuando ya hay desplazamiento posible.
  double _anchoRejilla = anchoMinimoCuadricula;
  double _anchoVisible = anchoMinimoCuadricula;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _mostrarColumnaInicial());
  }

  @override
  void dispose() {
    _controlador.dispose();
    super.dispose();
  }

  /// Desplaza la rejilla para que la columna inicial quede en el centro de lo visible (si hay algo que desplazar).
  void _mostrarColumnaInicial() {
    final columna = widget.columnaInicial;
    if (columna == null || !_controlador.hasClients) return;
    final anchoColumna = (_anchoRejilla - 6 * _separacion) / 7;
    final centro = columna * (anchoColumna + _separacion) + anchoColumna / 2;
    final destino = (centro - _anchoVisible / 2).clamp(0.0, _controlador.position.maxScrollExtent);
    _controlador.jumpTo(destino);
  }

  Widget _fila(List<DateTime> semana) {
    final celdas = <Widget>[];
    for (final dia in semana) {
      if (celdas.isNotEmpty) celdas.add(const SizedBox(width: _separacion));
      celdas.add(Expanded(child: widget.construirCelda(dia)));
    }
    if (!widget.crece) {
      return SizedBox(
        height: widget.alto,
        child: Row(children: celdas),
      );
    }
    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: widget.alto),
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
      builder: (context, restricciones) {
        final desplazable = restricciones.maxWidth < anchoMinimoCuadricula;
        _anchoVisible = restricciones.maxWidth;
        _anchoRejilla = math.max(restricciones.maxWidth, anchoMinimoCuadricula);
        final rejilla = SingleChildScrollView(
          controller: _controlador,
          scrollDirection: Axis.horizontal,
          child: Padding(
            padding: EdgeInsets.only(bottom: desplazable ? _aireParaLaBarra : 0),
            child: SizedBox(
              width: _anchoRejilla,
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
                  for (final semana in widget.semanas)
                    Padding(
                      padding: const EdgeInsets.only(top: _separacion),
                      child: _fila(semana),
                    ),
                ],
              ),
            ),
          ),
        );
        if (!desplazable) return rejilla;
        return Scrollbar(controller: _controlador, thumbVisibility: true, child: rejilla);
      },
    );
  }
}
