// Pruebas de la tarjeta "Disponibilidad de equipo" montada sola, con un "hoy" fijo (10 de marzo de 2027):
// rangos pedidos al cambiar de mes, leyenda según el rol, diálogo del día, reintento y ausencia de desbordes.
// Se simula solo la red con un MockClient; providers y widgets son los reales.

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/calendario/detalle_dia.dart';
import 'package:app/mi_portal/disponibilidad_equipo.dart';
import 'package:app/tema/tema.dart';

import '../calendario/apoyo_calendario.dart';

String _rango(Uri url) => '${url.queryParameters['desde']}..${url.queryParameters['hasta']}';

/// Monta la tarjeta dentro de una pantalla que se desplaza, con el tamaño y la escala de texto indicados.
Future<void> _abrir(
  WidgetTester tester,
  MockClient red, {
  Size tamano = const Size(1000, 900),
  double escalaDeTexto = 1,
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: MaterialApp(
        theme: temaGestio(),
        builder: (context, hijo) => MediaQuery(
          data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(escalaDeTexto)),
          child: hijo!,
        ),
        home: Scaffold(
          body: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: DisponibilidadEquipo(hoy: DateTime(2027, 3, 10)),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('anterior_y_siguiente_piden_el_rango_correcto', (tester) async {
    final registro = <Uri>[];
    await _abrir(tester, clienteCalendario('colaborador', registro: registro));
    expect(find.text('Disponibilidad de equipo — Marzo 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-02-28..2027-04-03');

    await tester.tap(find.byTooltip('Mes siguiente'));
    await tester.pumpAndSettle();
    expect(find.text('Disponibilidad de equipo — Abril 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-03-28..2027-05-01');

    await tester.tap(find.byTooltip('Mes anterior'));
    await tester.tap(find.byTooltip('Mes anterior'));
    await tester.pumpAndSettle();
    expect(find.text('Disponibilidad de equipo — Febrero 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-01-31..2027-03-06');
  });

  testWidgets('colaborador_pide_su_departamento_y_rrhh_toda_la_empresa', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'rrhh']) {
      final registro = <Uri>[];
      await _abrir(tester, clienteCalendario(rol, registro: registro));
      expect(registro.last.queryParameters.containsKey('departamento_id'), isFalse, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('rrhh_no_ve_dia_lleno_y_colaborador_si', (tester) async {
    await _abrir(tester, clienteCalendario('rrhh'));
    expect(find.text('Vacaciones'), findsOneWidget);
    expect(find.text('Día lleno'), findsNothing);
    await tester.pumpWidget(const SizedBox());

    await _abrir(tester, clienteCalendario('colaborador'));
    expect(find.text('Día lleno'), findsOneWidget);
  });

  testWidgets('tocar_un_dia_abre_el_dialogo', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(persona: 'Ana Ruiz', fechas: ['2027-03-02']),
          ],
        ),
      ),
    );
    await _abrir(tester, red);

    await tester.tap(find.byKey(const ValueKey('dia-2027-03-02')));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsOneWidget);
    expect(find.text('2 de marzo de 2027'), findsOneWidget);
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Ana Ruiz')), findsOneWidget);
  });

  testWidgets('en ancho la tarjeta muestra hoy en el panel', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(persona: 'Ana Ruiz', fechas: ['2027-03-10']),
          ],
        ),
      ),
    );
    await _abrir(tester, red, tamano: const Size(1600, 1000));

    expect(find.byType(AlertDialog), findsNothing);
    expect(find.text('10 de marzo de 2027'), findsOneWidget);
    expect(find.descendant(of: find.byType(DetalleDia), matching: find.text('Ana Ruiz')), findsOneWidget);
  });

  testWidgets('reintentar_recupera_la_tarjeta', (tester) async {
    var peticiones = 0;
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async {
        peticiones++;
        return peticiones == 1
            ? respuestaHttp({'error': 'interno', 'mensaje': 'Falló'}, 500)
            : respuestaHttp(
                respuestaJson(
                  eventos: [
                    eventoJson(persona: 'Ana Ruiz', fechas: ['2027-03-02']),
                  ],
                ),
              );
      },
    );
    await _abrir(tester, red);
    expect(find.text('No se pudo cargar el calendario.'), findsOneWidget);

    await tester.tap(find.text('Reintentar'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo cargar el calendario.'), findsNothing);
    expect(find.text('Ana Ruiz'), findsOneWidget);
  });

  testWidgets('mientras_carga_solo_espera_la_tarjeta_y_el_titulo_ya_es_del_mes_nuevo', (tester) async {
    final lenta = Completer<http.Response>();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (url) => url.queryParameters['desde'] == '2027-03-28'
          ? lenta.future
          : Future.value(
              respuestaHttp(
                respuestaJson(
                  eventos: [
                    eventoJson(persona: 'Marzo Vivo', fechas: ['2027-03-02']),
                  ],
                ),
              ),
            ),
    );
    await _abrir(tester, red);
    expect(find.text('Marzo Vivo'), findsOneWidget);

    await tester.tap(find.byTooltip('Mes siguiente'));
    await tester.pump();

    // Abril todavía no llegó: se ve la espera y nada de marzo.
    expect(find.text('Disponibilidad de equipo — Abril 2027'), findsOneWidget);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('Marzo Vivo'), findsNothing);
    lenta.complete(respuestaHttp(respuestaJson()));
    await tester.pumpAndSettle();
  });

  testWidgets('sin_desbordes_a_360_y_1280_px_ni_con_texto_a_1_5', (tester) async {
    for (final tamano in const [Size(360, 800), Size(1280, 900)]) {
      for (final escala in const [1.0, 1.5]) {
        await _abrir(
          tester,
          clienteCalendario(
            'rrhh',
            alCalendario: (_) async => respuestaHttp(
              respuestaJson(
                eventos: [
                  eventoJson(persona: 'Ana Ruiz', fechas: ['2027-03-02']),
                  eventoJson(tipo: 'permiso_dia', persona: 'Luis Peña', fechas: ['2027-03-02']),
                  eventoJson(persona: 'Eva Gil', fechas: ['2027-03-02']),
                ],
                feriados: [
                  {'fecha': '2027-03-01', 'nombre': 'Feriado de prueba con nombre largo'},
                ],
              ),
            ),
          ),
          tamano: tamano,
          escalaDeTexto: escala,
        );
        expect(tester.takeException(), isNull, reason: '$tamano x$escala');
        await tester.pumpWidget(const SizedBox());
      }
    }
  });
}
