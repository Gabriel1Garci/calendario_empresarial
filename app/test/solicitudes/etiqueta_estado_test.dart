// Pruebas del estilo de la etiqueta de estado de una solicitud.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/solicitudes/etiqueta_estado.dart';
import 'package:app/tema/tema.dart';

void main() {
  test('aprobada es verde, rechazada roja y cancelada gris', () {
    expect(estiloDeEstadoSolicitud('aprobada').fondo, colorSecundarioSuave);
    expect(estiloDeEstadoSolicitud('rechazada').fondo, colorErrorSuave);
    expect(estiloDeEstadoSolicitud('cancelada').fondo, colorNeutroSuave);
  });

  test('pendientes y devuelta son ámbar', () {
    for (final estado in ['pendiente_supervisor', 'pendiente_rrhh', 'devuelta']) {
      expect(estiloDeEstadoSolicitud(estado).fondo, colorAdvertenciaSuave, reason: estado);
    }
  });

  test('un estado desconocido se ve gris', () {
    expect(estiloDeEstadoSolicitud('inventado').fondo, colorNeutroSuave);
  });

  testWidgets('la etiqueta muestra el texto del estado', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: EtiquetaEstado(estado: 'pendiente_rrhh')),
      ),
    );
    expect(find.text('Pendiente de RRHH'), findsOneWidget);
  });
}
