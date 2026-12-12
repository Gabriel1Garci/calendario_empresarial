// Widget de presentación: la celda de un día, compartida por la vista de mes y la de semana.
// Sin estado: todo sale del `CalendarioEquipo` y del "hoy" que recibe. Cada celda es un botón accesible.
// El día elegido (`marcado`) lleva un borde del color primario y `selected` en la semántica.
// El fondo sigue una prioridad fija (ver `_fondoDelDia`); los eventos nunca se atenúan, ni en días no laborables.

import 'package:material_ui/material_ui.dart';

import '../feriados/feriados_api.dart';
import '../tema/tema.dart';
import 'calendario_api.dart';
import 'estilo_evento.dart';
import 'etiqueta_dia.dart';
import 'etiqueta_evento.dart';
import 'fechas_calendario.dart';

class CeldaDia extends StatelessWidget {
  final DateTime dia;
  final CalendarioEquipo calendario;
  final DateTime hoy;

  /// `false` para los días de relleno de otro mes: se ven atenuados y con el mes abreviado ("1 dic").
  final bool delMes;

  /// Cuántos eventos se listan; el resto se resume en "+N más". `null` los muestra todos (semana).
  final int? maxEventos;

  /// Segunda línea en cada evento (tipo y horario), como en la semana.
  final bool detallada;

  /// Es el día elegido cuyo detalle se ve en el panel: se dibuja con borde.
  final bool marcado;

  final void Function(DateTime) alElegir;

  const CeldaDia({
    super.key,
    required this.dia,
    required this.calendario,
    required this.hoy,
    required this.delMes,
    required this.alElegir,
    this.maxEventos,
    this.detallada = false,
    this.marcado = false,
  });

  /// Prioridad: feriado > evento propio > lleno > hoy > no laborable > normal. Los días de otro mes van en blanco.
  Color _fondoDelDia({
    required String? feriado,
    required EventoCalendario? propio,
    required bool lleno,
    required bool laborable,
  }) {
    if (!delMes) return Colors.white;
    if (feriado != null) return colorAdvertenciaSuave;
    if (propio != null) return estiloDeTipo(propio.tipo).fondo;
    if (lleno) return colorErrorSuave;
    if (dia == hoy) return colorPrimarioSuave;
    if (!laborable) return colorFondo;
    return colorEncabezadoTabla;
  }

  @override
  Widget build(BuildContext context) {
    final eventos = eventosPropiosPrimero(calendario.eventosDe(dia));
    final feriado = calendario.feriados[dia];
    final info = calendario.dias[dia];
    final lleno = info?.lleno ?? false;
    final laborable = info?.laborable ?? true;
    final propio = eventos.where((e) => e.esMio).firstOrNull;
    final visibles = maxEventos == null ? eventos : eventos.take(maxEventos!).toList();
    final ocultos = eventos.length - visibles.length;
    final pequeno = Theme.of(context).textTheme.labelSmall!;

    final contenido = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Cabecera(
          dia: dia,
          conMes: !delMes,
          laborable: laborable,
          esHoy: dia == hoy,
          iconoFeriado: feriado != null,
          lleno: lleno,
          propio: propio,
        ),
        if (feriado != null)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Text(
              feriado,
              maxLines: detallada ? 3 : 1,
              overflow: TextOverflow.ellipsis,
              style: pequeno.copyWith(color: colorAdvertenciaOscuro, fontWeight: FontWeight.w700, fontSize: 10),
            ),
          ),
        for (final evento in visibles)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: EtiquetaEvento(evento: evento, detallada: detallada),
          ),
        if (ocultos > 0)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Text(
              '+$ocultos más',
              style: pequeno.copyWith(color: colorPrimario, fontWeight: FontWeight.w700),
            ),
          ),
        if (eventos.isEmpty && lleno)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Text(
              'Cupo lleno',
              style: pequeno.copyWith(color: colorErrorOscuro, fontWeight: FontWeight.w700),
            ),
          )
        else if (eventos.isEmpty && !laborable && feriado == null)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Text('Descanso', style: pequeno.copyWith(color: colorNeutroOscuro)),
          ),
      ],
    );

    return Semantics(
      key: ValueKey('dia-${fechaParaApi(dia)}'),
      button: true,
      selected: marcado,
      label: etiquetaDelDia(dia, calendario, detallada: detallada),
      onTap: () => alElegir(dia),
      excludeSemantics: true,
      child: Material(
        color: _fondoDelDia(feriado: feriado, propio: propio, lleno: lleno, laborable: laborable),
        // Esquinas rectas; el borde va en el contorno de la celda, así no tapa el marcador "HOY".
        shape: marcado ? const Border.fromBorderSide(BorderSide(color: colorPrimario, width: 2)) : null,
        child: InkWell(
          onTap: () => alElegir(dia),
          child: Padding(
            padding: const EdgeInsets.all(8),
            // Solo el día de otro mes se atenúa; los eventos de un fin de semana se ven con todo su color.
            child: delMes ? contenido : Opacity(opacity: 0.6, child: contenido),
          ),
        ),
      ),
    );
  }
}

/// Fila de arriba de la celda: el número a la izquierda y, a la derecha, "HOY" y los iconos (feriado, lleno, propio).
class _Cabecera extends StatelessWidget {
  final DateTime dia;
  final bool conMes;
  final bool laborable;
  final bool esHoy;
  final bool iconoFeriado;
  final bool lleno;
  final EventoCalendario? propio;

  const _Cabecera({
    required this.dia,
    required this.conMes,
    required this.laborable,
    required this.esHoy,
    required this.iconoFeriado,
    required this.lleno,
    required this.propio,
  });

  @override
  Widget build(BuildContext context) {
    final texto = conMes ? '${dia.day} ${tituloDeMes(dia).substring(0, 3).toLowerCase()}' : '${dia.day}';
    final estiloNumero = Theme.of(context).textTheme.labelMedium!
        .copyWith(color: laborable ? colorPrimario : colorNeutroOscuro, fontWeight: FontWeight.w600);
    // Wrap: si el número y los iconos no caben en una línea (texto grande), los iconos pasan a la siguiente.
    return SizedBox(
      width: double.infinity,
      child: Wrap(
        alignment: WrapAlignment.spaceBetween,
        runSpacing: 2,
        children: [
          Text(texto, style: estiloNumero),
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 3,
            runSpacing: 2,
            children: [
              if (esHoy)
                Container(
                  color: colorPrimario,
                  padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
                  child: const Text(
                    'HOY',
                    style: TextStyle(color: colorTextoSobrePrimario, fontSize: 9, fontWeight: FontWeight.w700),
                  ),
                ),
              if (iconoFeriado) const Icon(Icons.flag, size: 13, color: colorAdvertenciaOscuro),
              if (lleno) const Icon(Icons.lock, size: 13, color: colorErrorOscuro),
              if (propio != null)
                Icon(estiloDeTipo(propio!.tipo).icono, size: 13, color: estiloDeTipo(propio!.tipo).texto),
            ],
          ),
        ],
      ),
    );
  }
}
