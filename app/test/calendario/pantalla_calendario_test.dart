// Pruebas de la pantalla Calendario (mes, semana, filtro, errores y carreras entre meses).

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/calendario/vista_semana.dart' show altoMaximoPanelSemana;
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

import 'apoyo_calendario.dart';

Finder _dia(int dia, {int mes = 3, int anio = 2027}) =>
    find.byKey(ValueKey('dia-$anio-${mes.toString().padLeft(2, '0')}-${dia.toString().padLeft(2, '0')}'));

Future<void> _tocar(WidgetTester tester, Finder finder) async {
  await tester.tap(finder);
  await tester.pumpAndSettle();
}

String _rango(Uri url) => '${url.queryParameters['desde']}..${url.queryParameters['hasta']}';

void main() {
  testWidgets('muestra_mes_con_eventos_y_feriado', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          feriados: [
            {'fecha': '2027-03-01', 'nombre': 'Feriado de prueba'},
          ],
          eventos: [
            eventoJson(fechas: ['2027-03-02', '2027-03-03']),
            eventoJson(tipo: 'permiso_dia', persona: 'Yo Misma', fechas: ['2027-03-04'], esMio: true),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.text('Marzo 2027'), findsOneWidget);
    expect(find.text('Feriado de prueba'), findsOneWidget);
    expect(find.text('Ana Ruiz'), findsNWidgets(2));
    expect(find.text('Mi permiso'), findsOneWidget);
    expect(find.text('Yo Misma'), findsNothing);
    expect(find.text('HOY'), findsOneWidget);
    for (final etiqueta in ['Dom', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb']) {
      expect(find.text(etiqueta), findsOneWidget, reason: etiqueta);
    }
  });

  testWidgets('mas_de_dos_eventos_muestra_mas_n_y_el_dialogo_los_lista', (tester) async {
    final nombres = ['Ana Ruiz', 'Beto Soto', 'Carla Paz', 'Dario Vega'];
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            for (var i = 0; i < nombres.length; i++) eventoJson(personaId: i + 1, persona: nombres[i]),
            eventoJson(
              tipo: 'permiso_horas',
              personaId: 9,
              persona: 'Eva Mora',
              horaInicio: '09:00',
              horaFin: '11:00',
              tipoPermiso: {'id': 1, 'nombre': 'Cita médica'},
            ),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.text('+3 más'), findsOneWidget);
    expect(find.text('Dario Vega'), findsNothing);

    await _tocar(tester, _dia(2));

    final dialogo = find.byType(AlertDialog);
    expect(dialogo, findsOneWidget);
    for (final nombre in [...nombres, 'Eva Mora']) {
      expect(
        find.descendant(of: dialogo, matching: find.text(nombre)),
        findsOneWidget,
        reason: nombre,
      );
    }
    expect(find.descendant(of: dialogo, matching: find.textContaining('09:00')), findsOneWidget);
    expect(find.descendant(of: dialogo, matching: find.textContaining('Cita médica')), findsOneWidget);
    // Con un departamento a la vista no hace falta repetirlo en cada persona.
    expect(find.descendant(of: dialogo, matching: find.text('Ventas')), findsNothing);
  });

  testWidgets('el_dialogo_de_toda_la_empresa_muestra_el_departamento', (tester) async {
    final red = clienteCalendario(
      'rrhh',
      alCalendario: (_) async => respuestaHttp(respuestaJson(departamento: null, eventos: [eventoJson()])),
    );
    await abrirCalendario(tester, red);

    await _tocar(tester, _dia(2));

    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Ventas')), findsOneWidget);
  });

  testWidgets('cambia_a_semana_y_muestra_las_horas', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(tipo: 'permiso_horas', fechas: ['2027-03-10'], horaInicio: '09:00', horaFin: '11:00'),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);
    expect(find.textContaining('09:00'), findsNothing);

    await _tocar(tester, find.text('Semana'));

    expect(find.text('7 – 13 mar 2027'), findsOneWidget);
    expect(find.textContaining('09:00'), findsOneWidget);
    expect(find.textContaining('11:00'), findsOneWidget);
    expect(find.text('Ana Ruiz'), findsOneWidget);
  });

  testWidgets('anterior_siguiente_y_hoy_piden_el_rango_correcto', (tester) async {
    final registro = <Uri>[];
    await abrirCalendario(tester, clienteCalendario('colaborador', registro: registro));
    expect(_rango(registro.last), '2027-02-28..2027-04-03');
    expect(registro.last.queryParameters.containsKey('departamento_id'), isFalse);

    await _tocar(tester, find.text('Siguiente'));
    expect(find.text('Abril 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-03-28..2027-05-01');

    await _tocar(tester, find.text('Hoy'));
    expect(find.text('Marzo 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-02-28..2027-04-03');

    await _tocar(tester, find.text('Anterior'));
    await _tocar(tester, find.text('Anterior'));
    expect(find.text('Enero 2027'), findsOneWidget);
    expect(_rango(registro.last), '2026-12-27..2027-02-06');

    await _tocar(tester, find.text('Hoy'));
    await _tocar(tester, find.text('Semana'));
    expect(_rango(registro.last), '2027-03-07..2027-03-13');
    await _tocar(tester, find.text('Siguiente'));
    expect(find.text('14 – 20 mar 2027'), findsOneWidget);
    expect(_rango(registro.last), '2027-03-14..2027-03-20');
    await _tocar(tester, find.text('Anterior'));
    await _tocar(tester, find.text('Anterior'));
    expect(_rango(registro.last), '2027-02-28..2027-03-06');
  });

  testWidgets('de_mes_a_semana_usa_el_dia_elegido_hoy_o_la_primera_semana', (tester) async {
    final red = clienteCalendario('colaborador');
    // Se elige un día: la semana es la de ese día.
    await abrirCalendario(tester, red);
    await _tocar(tester, _dia(17));
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    await _tocar(tester, find.text('Semana'));
    expect(find.text('14 – 20 mar 2027'), findsOneWidget);
    await _tocar(tester, find.text('Mes'));
    expect(find.text('Marzo 2027'), findsOneWidget);

    // Sin día elegido y con hoy en el mes: la semana de hoy.
    await tester.pumpWidget(const SizedBox());
    await abrirCalendario(tester, red);
    await _tocar(tester, find.text('Semana'));
    expect(find.text('7 – 13 mar 2027'), findsOneWidget);

    // Hoy fuera del mes visible: la primera semana del mes.
    await tester.pumpWidget(const SizedBox());
    await abrirCalendario(tester, red);
    await _tocar(tester, find.text('Siguiente'));
    await _tocar(tester, find.text('Semana'));
    expect(find.text('28 mar – 3 abr 2027'), findsOneWidget);
  });

  testWidgets('de_semana_a_mes_vuelve_al_mes_de_esa_semana', (tester) async {
    final red = clienteCalendario('colaborador');
    // La semana 28 feb – 6 mar se abrió desde marzo: al volver, marzo.
    await abrirCalendario(tester, red, hoy: DateTime(2027, 3, 1));
    await _tocar(tester, find.text('Semana'));
    expect(find.text('28 feb – 6 mar 2027'), findsOneWidget);
    await _tocar(tester, find.text('Mes'));
    expect(find.text('Marzo 2027'), findsOneWidget);

    // Moviéndose por semanas el mes sigue al día de referencia.
    await _tocar(tester, find.text('Semana'));
    for (var i = 0; i < 5; i++) {
      await _tocar(tester, find.text('Siguiente'));
    }
    await _tocar(tester, find.text('Mes'));
    expect(find.text('Abril 2027'), findsOneWidget);
  });

  testWidgets('rrhh_filtra_por_departamento', (tester) async {
    final registro = <Uri>[];
    final red = clienteCalendario(
      'rrhh',
      registro: registro,
      departamentos: [departamentoJson(1, 'Compras'), departamentoJson(2, 'Ventas')],
      alCalendario: (url) async => respuestaHttp(
        respuestaJson(
          departamento: url.queryParameters.containsKey('departamento_id') ? {'id': 2, 'nombre': 'Ventas'} : null,
        ),
      ),
    );
    await abrirCalendario(tester, red);
    expect(find.text('Toda la empresa'), findsOneWidget);
    expect(find.text('Día lleno'), findsNothing);
    expect(registro.last.queryParameters.containsKey('departamento_id'), isFalse);

    await _tocar(tester, find.text('Toda la empresa'));
    await _tocar(tester, find.text('Ventas').last);

    expect(registro.last.queryParameters['departamento_id'], '2');
    // Con un departamento a la vista aparece "Día lleno" en la leyenda.
    expect(find.text('Día lleno'), findsOneWidget);
  });

  testWidgets('gerencia_ve_el_filtro_y_colaborador_no', (tester) async {
    await abrirCalendario(tester, clienteCalendario('gerencia', departamentos: [departamentoJson(1, 'Compras')]));
    expect(find.text('Departamento'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());

    for (final rol in ['colaborador', 'supervisor']) {
      await abrirCalendario(tester, clienteCalendario(rol));
      expect(find.text('Departamento'), findsNothing, reason: rol);
      expect(find.text('Toda la empresa'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('colaborador_no_ve_el_filtro', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'));
    expect(find.byType(DropdownButtonFormField<int?>), findsNothing);
  });

  testWidgets('dia_lleno_con_candado', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          dias: [
            {'fecha': '2027-03-03', 'laborable': true, 'lleno': true},
            {'fecha': '2027-03-04', 'laborable': true, 'lleno': false},
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.descendant(of: _dia(3), matching: find.byIcon(Icons.lock)), findsOneWidget);
    expect(find.descendant(of: _dia(3), matching: find.text('Cupo lleno')), findsOneWidget);
    expect(find.descendant(of: _dia(4), matching: find.byIcon(Icons.lock)), findsNothing);
  });

  testWidgets('error_de_la_api_con_boton_reintentar', (tester) async {
    var fallar = true;
    var peticiones = 0;
    final segunda = Completer<http.Response>();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) {
        peticiones++;
        if (fallar) return Future.value(respuestaHttp({'error': 'interno', 'mensaje': 'Falló.'}, 500));
        return segunda.future;
      },
    );
    await abrirCalendario(tester, red);

    // Un solo intento: sin reintentos automáticos escondidos, el error se ve de inmediato.
    expect(peticiones, 1);
    expect(find.text('No se pudo cargar el calendario.'), findsOneWidget);
    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.text('Marzo 2027'), findsOneWidget);

    fallar = false;
    await tester.tap(find.text('Reintentar'));
    await tester.pump();

    // Mientras llega la nueva respuesta se ve la espera, no el error anterior.
    expect(peticiones, 2);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('No se pudo cargar el calendario.'), findsNothing);

    segunda.complete(respuestaHttp(respuestaJson(eventos: [eventoJson()])));
    await tester.pumpAndSettle();
    expect(find.text('Ana Ruiz'), findsOneWidget);
  });

  testWidgets('sin_departamento_muestra_el_mensaje_de_la_api', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async =>
          respuestaHttp({'error': 'sin_departamento', 'mensaje': 'Aún no tienes un departamento asignado.'}, 409),
    );
    await abrirCalendario(tester, red);

    expect(find.text('Aún no tienes un departamento asignado.'), findsOneWidget);
    expect(find.text('Reintentar'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('respuesta_lenta_de_un_mes_anterior_no_se_pinta', (tester) async {
    final lenta = Completer<http.Response>();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (url) {
        if (url.queryParameters['desde'] == '2027-02-28') return lenta.future;
        return Future.value(
          respuestaHttp(
            respuestaJson(
              eventos: [
                eventoJson(persona: 'Abril Vivo', fechas: ['2027-04-05']),
              ],
            ),
          ),
        );
      },
    );
    // El primer mes queda cargando: se ve la espera y el título, nunca datos ajenos.
    tester.view.physicalSize = const Size(1280, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await abrirSinEsperar(tester, red);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);

    await tester.tap(find.text('Siguiente'));
    await tester.pump();
    expect(find.text('Abril 2027'), findsOneWidget);
    await tester.pumpAndSettle();
    expect(find.text('Abril Vivo'), findsOneWidget);

    lenta.complete(
      respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(persona: 'Marzo Tardío', fechas: ['2027-03-10']),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Marzo Tardío'), findsNothing);
    expect(find.text('Abril Vivo'), findsOneWidget);
    expect(find.text('Abril 2027'), findsOneWidget);
  });

  testWidgets('mientras_carga_un_mes_no_se_ven_los_eventos_del_anterior', (tester) async {
    final lenta = Completer<http.Response>();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (url) {
        if (url.queryParameters['desde'] == '2027-03-28') return lenta.future;
        return Future.value(
          respuestaHttp(
            respuestaJson(
              eventos: [
                eventoJson(persona: 'Marzo Vivo', fechas: ['2027-03-10']),
              ],
            ),
          ),
        );
      },
    );
    await abrirCalendario(tester, red);
    expect(find.text('Marzo Vivo'), findsOneWidget);

    await tester.tap(find.text('Siguiente'));
    await tester.pump();

    expect(find.text('Abril 2027'), findsOneWidget);
    expect(find.text('Marzo Vivo'), findsNothing);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    lenta.complete(respuestaHttp(respuestaJson()));
    await tester.pumpAndSettle();
  });

  testWidgets('no_repite_la_peticion_si_el_rango_no_cambia', (tester) async {
    final registro = <Uri>[];
    final red = clienteCalendario(
      'colaborador',
      registro: registro,
      alCalendario: (_) async => respuestaHttp(respuestaJson(eventos: [eventoJson()])),
    );
    await abrirCalendario(tester, red);
    expect(registro, hasLength(1));

    // "Hoy" estando ya en el mes de hoy, y abrir y cerrar un día, no piden nada.
    await _tocar(tester, find.text('Hoy'));
    await _tocar(tester, _dia(2));
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(registro, hasLength(1));
  });

  testWidgets('vacaciones_en_fin_de_semana_siguen_legibles', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          dias: [
            {'fecha': '2027-03-06', 'laborable': false, 'lleno': false},
            {'fecha': '2027-03-07', 'laborable': false, 'lleno': false},
          ],
          eventos: [
            eventoJson(fechas: ['2027-03-06']),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    final atenuados = find.ancestor(
      of: find.text('Ana Ruiz'),
      matching: find.byWidgetPredicate((w) => w is Opacity && w.opacity < 1),
    );
    expect(find.text('Ana Ruiz'), findsOneWidget);
    expect(atenuados, findsNothing);
    // El domingo sin eventos sí se marca como descanso.
    expect(find.text('Descanso'), findsOneWidget);
  });

  testWidgets('el_dialogo_se_cierra_con_escape_y_se_desplaza_con_muchas_personas', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [for (var i = 0; i < 40; i++) eventoJson(personaId: i + 1, persona: 'Persona numero $i')],
        ),
      ),
    );
    await abrirCalendario(tester, red, tamano: const Size(1000, 600));

    await _tocar(tester, _dia(2));
    expect(find.byType(AlertDialog), findsOneWidget);
    final ultima = find.descendant(of: find.byType(AlertDialog), matching: find.text('Persona numero 39'));
    await tester.scrollUntilVisible(
      ultima,
      200,
      scrollable: find.descendant(of: find.byType(AlertDialog), matching: find.byType(Scrollable)).first,
    );
    expect(ultima, findsOneWidget);
    expect(tester.takeException(), isNull);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('cada_dia_es_un_boton_con_etiqueta_accesible', (tester) async {
    final semantica = tester.ensureSemantics();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(personaId: 1, persona: 'Ana Ruiz'),
            eventoJson(personaId: 1, persona: 'Ana Ruiz', tipo: 'permiso_dia'),
            eventoJson(personaId: 2, persona: 'Beto Soto'),
            eventoJson(personaId: 3, persona: 'Carla Paz'),
            eventoJson(personaId: 4, persona: 'Dario Vega', fechas: ['2027-03-03']),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.bySemanticsLabel('2 de marzo, 3 personas fuera'), findsOneWidget);
    expect(find.bySemanticsLabel('3 de marzo, 1 persona fuera'), findsOneWidget);
    expect(find.bySemanticsLabel('4 de marzo, nadie fuera'), findsOneWidget);
    expect(tester.getSemantics(_dia(2)), isSemantics(isButton: true, label: '2 de marzo, 3 personas fuera'));
    semantica.dispose();
  });

  testWidgets('sin_desbordes_a_360_y_1280_px', (tester) async {
    const nombreLargo = 'María de los Ángeles Fernández-Rodríguez de la Concepción Ortega';
    const departamentoLargo = 'Departamento de Operaciones Logísticas y Distribución Nacional';
    final red = clienteCalendario(
      'rrhh',
      departamentos: [departamentoJson(2, departamentoLargo)],
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          departamento: {'id': 2, 'nombre': departamentoLargo},
          feriados: [
            {'fecha': '2027-05-05', 'nombre': 'Conmemoración nacional con un nombre larguísimo de verdad'},
          ],
          dias: [
            {'fecha': '2027-05-04', 'laborable': true, 'lleno': true},
          ],
          eventos: [
            for (var i = 0; i < 5; i++)
              eventoJson(
                personaId: i + 1,
                persona: nombreLargo,
                departamento: departamentoLargo,
                fechas: ['2027-05-04', '2027-05-05', '2027-05-02'],
                tipo: i == 0 ? 'permiso_horas' : 'vacaciones',
                horaInicio: i == 0 ? '09:00' : null,
                horaFin: i == 0 ? '11:00' : null,
                tipoPermiso: i == 0 ? {'id': 1, 'nombre': 'Cita médica de un nombre bastante largo también'} : null,
                esMio: i == 1,
              ),
          ],
        ),
      ),
    );
    for (final tamano in [const Size(360, 800), const Size(1280, 900)]) {
      await abrirCalendario(tester, red, tamano: tamano, hoy: DateTime(2027, 5, 5));
      expect(tester.takeException(), isNull, reason: 'mes $tamano');

      await _tocar(tester, _dia(4, mes: 5));
      expect(tester.takeException(), isNull, reason: 'diálogo $tamano');
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();

      await _tocar(tester, find.text('Semana'));
      expect(tester.takeException(), isNull, reason: 'semana $tamano');
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('lo_propio_se_ve_siempre_antes_de_mas_n', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(personaId: 1, persona: 'Ana Ruiz'),
            eventoJson(personaId: 2, persona: 'Beto Soto'),
            eventoJson(personaId: 3, persona: 'Carla Paz'),
            eventoJson(personaId: 9, persona: 'Yo Misma', esMio: true),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.text('Mis vacaciones'), findsOneWidget);
    expect(find.text('+2 más'), findsOneWidget);
    // El resto conserva su orden: Ana se ve; Beto y Carla quedan en "+N más".
    expect(find.text('Ana Ruiz'), findsOneWidget);
    expect(find.text('Beto Soto'), findsNothing);
    // El propio va primero dentro de la celda.
    expect(tester.getTopLeft(find.text('Mis vacaciones')).dy < tester.getTopLeft(find.text('Ana Ruiz')).dy, isTrue);
  });

  testWidgets('en_la_semana_la_etiqueta_accesible_lista_personas_y_horas', (tester) async {
    final semantica = tester.ensureSemantics();
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(tipo: 'permiso_horas', fechas: ['2027-03-10'], horaInicio: '09:00', horaFin: '11:00'),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);
    // En el mes la etiqueta sigue siendo corta.
    expect(find.bySemanticsLabel('10 de marzo, 1 persona fuera'), findsOneWidget);

    await _tocar(tester, find.text('Semana'));

    expect(find.bySemanticsLabel('10 de marzo, 1 persona fuera: Ana Ruiz, Permiso 09:00 – 11:00'), findsOneWidget);
    semantica.dispose();
  });

  testWidgets('el_dialogo_empieza_con_mayuscula', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(respuestaJson(eventos: [eventoJson()])),
    );
    await abrirCalendario(tester, red);

    await _tocar(tester, _dia(4));
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Nadie fuera')), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    await _tocar(tester, _dia(2));
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('1 persona fuera')), findsOneWidget);
  });

  testWidgets('en_semana_con_muchas_personas_el_panel_no_pasa_del_alto_de_la_semana', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            for (var i = 0; i < 40; i++)
              eventoJson(personaId: i + 1, persona: 'Persona numero $i', fechas: ['2027-03-10']),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red, tamano: const Size(1600, 1000));
    await _tocar(tester, find.text('Semana'));

    await _tocar(tester, _dia(10));

    final alturaPanel = tester.getSize(find.byKey(const ValueKey('panel-detalle-dia'))).height;
    expect(alturaPanel, lessThanOrEqualTo(altoMaximoPanelSemana));
    expect(tester.takeException(), isNull);
  });

  testWidgets('al cambiar de mes el panel invita a elegir un día', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(respuestaJson(eventos: [eventoJson()])),
    );
    await abrirCalendario(tester, red, tamano: const Size(1600, 1000));

    await _tocar(tester, _dia(2));
    expect(find.byType(AlertDialog), findsNothing);
    expect(find.text('2 de marzo de 2027'), findsOneWidget);

    await _tocar(tester, find.text('Siguiente'));
    expect(find.text('Elige un día para ver quién está fuera.'), findsOneWidget);
  });

  testWidgets('sin_desbordes_con_texto_grande_a_360_y_1280_px', (tester) async {
    tester.platformDispatcher.textScaleFactorTestValue = 1.5;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    const nombreLargo = 'María de los Ángeles Fernández-Rodríguez de la Concepción Ortega';
    const departamentoLargo = 'Departamento de Operaciones Logísticas y Distribución Nacional';
    final red = clienteCalendario(
      'rrhh',
      departamentos: [departamentoJson(2, departamentoLargo)],
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          departamento: {'id': 2, 'nombre': departamentoLargo},
          feriados: [
            {'fecha': '2027-05-05', 'nombre': 'Conmemoración nacional con un nombre larguísimo de verdad'},
          ],
          dias: [
            {'fecha': '2027-05-04', 'laborable': true, 'lleno': true},
          ],
          eventos: [
            for (var i = 0; i < 5; i++)
              eventoJson(
                personaId: i + 1,
                persona: nombreLargo,
                departamento: departamentoLargo,
                fechas: ['2027-05-04', '2027-05-05', '2027-05-02'],
                esMio: i == 1,
              ),
          ],
        ),
      ),
    );
    for (final tamano in [const Size(360, 800), const Size(1280, 900)]) {
      await abrirCalendario(tester, red, tamano: tamano, hoy: DateTime(2027, 5, 5));
      expect(tester.takeException(), isNull, reason: 'mes $tamano');
      await _tocar(tester, find.text('Semana'));
      expect(tester.takeException(), isNull, reason: 'semana $tamano');
      await tester.pumpWidget(const SizedBox());
    }
  });

  group('navegación', () {
    Future<void> abrirAplicacion(WidgetTester tester, String rol) async {
      tester.view.physicalSize = const Size(1280, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        ProviderScope(
          overrides: [httpClienteProvider.overrideWithValue(clienteCalendario(rol))],
          child: const AplicacionGestio(),
        ),
      );
      await tester.pumpAndSettle();
    }

    ProviderContainer contenedor(WidgetTester tester) =>
        ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));

    testWidgets('admin_no_entra_a_calendario', (tester) async {
      await abrirAplicacion(tester, 'admin');
      // El menú no lo ofrece...
      expect(find.widgetWithText(TextButton, 'Calendario'), findsNothing);
      // ...y la ruta escrita a mano tampoco.
      contenedor(tester).read(rutasProvider).go('/calendario');
      await tester.pumpAndSettle();

      expect(find.text('Hola, Sara'), findsOneWidget);
      expect(find.text('Anterior'), findsNothing);
    });

    testWidgets('gerencia_ve_inicio_y_calendario', (tester) async {
      await abrirAplicacion(tester, 'gerencia');
      expect(find.widgetWithText(TextButton, 'Inicio'), findsOneWidget);
      expect(find.widgetWithText(TextButton, 'Calendario'), findsOneWidget);
      expect(find.widgetWithText(TextButton, 'Mis solicitudes'), findsNothing);

      await tester.tap(find.widgetWithText(TextButton, 'Calendario'));
      await tester.pumpAndSettle();

      expect(find.text('Anterior'), findsOneWidget);
      expect(find.text('Toda la empresa'), findsOneWidget);
    });

    testWidgets('colaborador_entra_a_calendario_por_el_menu_y_por_la_ruta', (tester) async {
      await abrirAplicacion(tester, 'colaborador');
      await tester.tap(find.widgetWithText(TextButton, 'Calendario'));
      await tester.pumpAndSettle();
      expect(find.text('Anterior'), findsOneWidget);

      contenedor(tester).read(rutasProvider).go('/');
      await tester.pumpAndSettle();
      expect(find.text('Anterior'), findsNothing);
      contenedor(tester).read(rutasProvider).go('/calendario');
      await tester.pumpAndSettle();
      expect(find.text('Anterior'), findsOneWidget);
    });
  });
}
