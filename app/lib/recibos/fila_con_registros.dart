// Widget de presentación: una fila de concepto y monto del recibo que, si la originaron registros (solicitudes,
// incidencias, horas extra), añade el desplegable "N registros" con el detalle. Lo comparten el detalle de RRHH
// (borrador) y `VistaRecibo` (cerrada, XIII mes y Mis recibos), así la trazabilidad se ve igual en todos lados.

import 'package:material_ui/material_ui.dart';

import '../feriados/feriados_api.dart';
import '../planilla/planilla_api.dart';
import 'modelo_recibo.dart';

const _nombresDeRegistro = {'solicitud': 'Solicitud', 'incidencia': 'Incidencia', 'tramo_horas_extra': 'Horas extra'};

/// Concepto, cantidad (si hay), monto, nota de origen del ajuste y el desplegable "N registros".
/// Las subfilas de `fila` (bonos uno a uno) las dibuja quien lo usa.
class FilaConRegistros extends StatelessWidget {
  final FilaMonto fila;

  /// Margen izquierdo de la fila.
  final double sangria;

  const FilaConRegistros({super.key, required this.fila, this.sangria = 0});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Padding(
      padding: EdgeInsets.only(left: sangria, top: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(child: Text(fila.concepto)),
              const SizedBox(width: 8),
              // Wrap: con la cantidad en 2 decimales ("×11.00") la fila cabe en pantallas angostas bajando el monto.
              Flexible(
                child: Wrap(
                  alignment: WrapAlignment.end,
                  spacing: 8,
                  children: [if (fila.cantidad != null) Text('×${fila.cantidad}'), Text(dinero(fila.monto))],
                ),
              ),
            ],
          ),
          if (fila.nota != null) Text(fila.nota!, style: tema.textTheme.bodySmall),
          if (fila.cantidadRegistros > 0)
            Theme(
              data: tema.copyWith(dividerColor: Colors.transparent),
              child: ExpansionTile(
                dense: true,
                tilePadding: EdgeInsets.zero,
                childrenPadding: const EdgeInsets.only(left: 12),
                expandedAlignment: Alignment.centerLeft,
                expandedCrossAxisAlignment: CrossAxisAlignment.start,
                title: Text(textoDeRegistros(fila.cantidadRegistros)),
                children: [
                  for (final r in fila.registros)
                    Text(
                      '${_nombresDeRegistro[r.tipoRegistro] ?? r.tipoRegistro} · ${fechaParaPersonas(r.fecha)}'
                      '${r.conEfecto ? '' : ' (sin efecto)'}',
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
