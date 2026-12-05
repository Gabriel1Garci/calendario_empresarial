// Widget de presentación: diálogo "Detalle" de un evento de auditoría. Compara el valor anterior y el nuevo, una fila
// por clave. Los valores son JSON arbitrario y siempre se muestran como texto plano (nunca como marcado).

import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import 'auditoria_api.dart';

/// Texto plano de un valor JSON: texto tal cual, `null` vacío, el resto (números, listas, objetos) con `jsonEncode`.
String textoDeValor(Object? valor) => switch (valor) {
  null => '',
  String texto => texto,
  _ => jsonEncode(valor),
};

/// Filas (clave, antes, después) del detalle: la unión de las claves de ambos objetos, en orden de aparición, con el
/// lado que falta vacío. Si algún valor no es un objeto, una sola fila "Valor" con los dos lados.
List<(String, String, String)> filasDeDetalle(Object? anterior, Object? nuevo) {
  final ambosSonObjetos = (anterior == null || anterior is Map) && (nuevo == null || nuevo is Map);
  if (!ambosSonObjetos) return [('Valor', textoDeValor(anterior), textoDeValor(nuevo))];
  final antes = anterior as Map<String, dynamic>? ?? const {};
  final despues = nuevo as Map<String, dynamic>? ?? const {};
  return [
    for (final clave in {...antes.keys, ...despues.keys})
      (clave, textoDeValor(antes[clave]), textoDeValor(despues[clave])),
  ];
}

/// Abre el detalle del evento; se cierra con "Cerrar".
Future<void> mostrarDetalleEvento(BuildContext context, EventoAuditoria evento) => showDialog<void>(
  context: context,
  builder: (_) => AlertDialog(
    title: Text(evento.accionTexto),
    content: SizedBox(
      width: 520,
      child: SingleChildScrollView(
        child: Table(
          columnWidths: const {0: IntrinsicColumnWidth()},
          defaultVerticalAlignment: TableCellVerticalAlignment.top,
          children: [
            const TableRow(
              children: [
                Padding(
                  padding: EdgeInsets.all(6),
                  child: Text('Campo', style: TextStyle(fontWeight: FontWeight.bold)),
                ),
                Padding(
                  padding: EdgeInsets.all(6),
                  child: Text('Antes', style: TextStyle(fontWeight: FontWeight.bold)),
                ),
                Padding(
                  padding: EdgeInsets.all(6),
                  child: Text('Después', style: TextStyle(fontWeight: FontWeight.bold)),
                ),
              ],
            ),
            for (final (clave, antes, despues) in filasDeDetalle(evento.valorAnterior, evento.valorNuevo))
              TableRow(
                children: [
                  Padding(padding: const EdgeInsets.all(6), child: Text(clave)),
                  Padding(padding: const EdgeInsets.all(6), child: Text(antes)),
                  Padding(padding: const EdgeInsets.all(6), child: Text(despues)),
                ],
              ),
          ],
        ),
      ),
    ),
    actions: [
      Builder(
        builder: (contexto) => TextButton(onPressed: () => Navigator.pop(contexto), child: const Text('Cerrar')),
      ),
    ],
  ),
);
