// Widget de presentación: las cuatro tarjetas del saldo (Disponibles, Acumulados, Tomados, En trámite).
// Ocupan todo el ancho en partes iguales y con la misma altura (cuatro por fila, dos en pantallas angostas o una
// por fila con `enColumna`); Disponibles va destacada con su barra.
// Cada tarjeta expone su etiqueta y su número juntos al lector de pantalla ("Disponibles: 8.64 días").

import 'package:material_ui/material_ui.dart';

import '../saldo/saldo_api.dart';
import '../tema/tema.dart';
import 'proporcion_disponible.dart';

/// Desde este ancho las cuatro tarjetas van en una sola fila; debajo, de dos en dos.
const double anchoParaCuatroPorFila = 720;

const double _separacion = 16;

class TarjetasSaldo extends StatelessWidget {
  final SaldoDias saldo;

  /// `false` si RRHH aún no registra la fecha de ingreso: no se afirma que acumula días.
  final bool acumula;

  /// `true` pone una tarjeta por fila (columna estrecha de Mi portal), con la misma separación.
  final bool enColumna;

  const TarjetasSaldo({super.key, required this.saldo, required this.acumula, this.enColumna = false});

  @override
  Widget build(BuildContext context) {
    final tarjetas = [
      _TarjetaSaldo(
        etiqueta: 'Disponibles',
        dias: saldo.disponibles,
        icono: Icons.beach_access,
        enError: saldo.esNegativo,
        destacada: true,
        proporcion: proporcionDisponible(saldo),
        conNota: acumula,
      ),
      _TarjetaSaldo(etiqueta: 'Acumulados', dias: saldo.acumulados, icono: Icons.trending_up),
      _TarjetaSaldo(etiqueta: 'Tomados', dias: saldo.tomados, icono: Icons.event_available),
      _TarjetaSaldo(etiqueta: 'En trámite', dias: saldo.enTramite, icono: Icons.hourglass_empty),
    ];
    return LayoutBuilder(
      builder: (context, restricciones) {
        final porFila = enColumna ? 1 : (restricciones.maxWidth >= anchoParaCuatroPorFila ? 4 : 2);
        return Column(
          children: [
            for (var inicio = 0; inicio < tarjetas.length; inicio += porFila) ...[
              if (inicio > 0) const SizedBox(height: _separacion),
              _FilaDeTarjetas(tarjetas: tarjetas.sublist(inicio, inicio + porFila)),
            ],
          ],
        );
      },
    );
  }
}

/// Una fila de tarjetas de igual ancho y de la misma altura (la de la más alta).
class _FilaDeTarjetas extends StatelessWidget {
  final List<Widget> tarjetas;

  const _FilaDeTarjetas({required this.tarjetas});

  @override
  Widget build(BuildContext context) {
    return IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < tarjetas.length; i++) ...[
            if (i > 0) const SizedBox(width: _separacion),
            Expanded(child: tarjetas[i]),
          ],
        ],
      ),
    );
  }
}

class _TarjetaSaldo extends StatelessWidget {
  final String etiqueta;
  final String dias;
  final IconData icono;

  /// Pinta el número con el color de error (saldo negativo).
  final bool enError;

  /// Fondo primario con texto blanco, barra de progreso y nota.
  final bool destacada;

  /// Parte disponible entre 0 y 1; `null` no dibuja la barra.
  final double? proporcion;

  /// Muestra cómo se acumulan los días (solo en la destacada).
  final bool conNota;

  const _TarjetaSaldo({
    required this.etiqueta,
    required this.dias,
    required this.icono,
    this.enError = false,
    this.destacada = false,
    this.proporcion,
    this.conNota = false,
  });

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final colorTexto = destacada ? colorTextoSobrePrimario : tema.colorScheme.onSurface;
    final colorNumero = enError ? tema.colorScheme.error : colorTexto;
    // `excludeSemantics` evita que se lean por separado la etiqueta y el número.
    return Semantics(
      container: true,
      excludeSemantics: true,
      label: '$etiqueta: $dias días',
      child: Card(
        margin: EdgeInsets.zero,
        color: destacada ? colorPrimario : null,
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      etiqueta,
                      style: tema.textTheme.labelLarge?.copyWith(color: colorTexto),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  _RecuadroIcono(icono: icono, destacada: destacada),
                ],
              ),
              const SizedBox(height: 12),
              Row(
                crossAxisAlignment: CrossAxisAlignment.baseline,
                textBaseline: TextBaseline.alphabetic,
                children: [
                  Flexible(
                    child: Text(
                      dias,
                      style: tema.textTheme.displaySmall?.copyWith(
                        fontSize: 36,
                        fontWeight: FontWeight.w800,
                        color: colorNumero,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: 6),
                  Text('días', style: tema.textTheme.bodyMedium?.copyWith(color: colorTexto)),
                ],
              ),
              if (destacada) ...[
                const SizedBox(height: 12),
                if (proporcion != null) ...[
                  LinearProgressIndicator(
                    value: proporcion,
                    minHeight: 8,
                    color: colorSecundario,
                    backgroundColor: colorRecuadroSobrePrimario,
                  ),
                  const SizedBox(height: 12),
                ],
                if (conNota)
                  Text(
                    'Acumulas 1 día por cada 11 días.',
                    style: tema.textTheme.bodySmall?.copyWith(color: colorTexto),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Icono dentro de un recuadro de color suave (esquinas rectas).
class _RecuadroIcono extends StatelessWidget {
  final IconData icono;
  final bool destacada;

  const _RecuadroIcono({required this.icono, required this.destacada});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(8),
      color: destacada ? colorRecuadroSobrePrimario : colorSecundarioSuave,
      child: Icon(icono, size: 22, color: destacada ? colorTextoSobrePrimario : colorSecundario),
    );
  }
}
