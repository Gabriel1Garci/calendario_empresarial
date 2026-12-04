// Pruebas de los eventos nuevos del calendario: ausencia, tardanza y horas extra (cuadrícula, diálogo, etiqueta
// accesible y leyenda).

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/calendario/calendario_api.dart';
import 'package:app/calendario/etiqueta_dia.dart';
import 'package:app/calendario/etiqueta_evento.dart';

import 'apoyo_calendario.dart';

Finder _dia(int dia) => find.byKey(ValueKey('dia-2027-03-${dia.toString().padLeft(2, '0')}'));

Future<void> _tocar(WidgetTester tester, Finder finder) async {
  await tester.tap(finder);
  await tester.pumpAndSettle();
}

EventoCalendario _evento(String tipo, int personaId, {bool mio = false}) => EventoCalendario(
  tipo: tipo,
  personaId: personaId,
  persona: 'Persona $personaId',
  departamento: 'Ventas',
  fechas: [DateTime(2027, 3, 2)],
  esMio: mio,
);

void main() {
  final dia = DateTime(2027, 3, 2);

  test('el_evento_lee_el_motivo_y_es_nulo_si_no_llega', () {
    final con = EventoCalendario.fromJson(eventoJson(tipo: 'ausencia')..['motivo'] = 'Enfermedad');
    final sin = EventoCalendario.fromJson(eventoJson(tipo: 'ausencia'));
    expect(con.motivo, 'Enfermedad');
    expect(sin.motivo, isNull);
  });

  test('textos_propios_de_los_tipos_nuevos', () {
    expect(textoEventoPropio(_evento('ausencia', 1, mio: true)), 'Mi ausencia');
    expect(textoEventoPropio(_evento('tardanza', 1, mio: true)), 'Mi tardanza');
    expect(textoEventoPropio(_evento('horas_extra', 1, mio: true)), 'Mis horas extra');
  });

  test('tardanza_y_horas_extra_no_son_una_persona_fuera', () {
    final calendario = CalendarioEquipo(
      eventos: [_evento('ausencia', 1), _evento('tardanza', 2), _evento('horas_extra', 3), _evento('vacaciones', 1)],
    );
    expect(personasFuera(calendario.eventosDe(dia)), 1);
    expect(etiquetaDelDia(dia, calendario), '2 de marzo, 1 persona fuera');
    final soloTardanza = CalendarioEquipo(eventos: [_evento('tardanza', 2), _evento('horas_extra', 3)]);
    expect(etiquetaDelDia(dia, soloTardanza), '2 de marzo, nadie fuera');
  });

  testWidgets('calendario_pinta_ausencia_tardanza_y_horas_extra', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(tipo: 'ausencia', personaId: 1, persona: 'Ana Ruiz', fechas: ['2027-03-02']),
            eventoJson(tipo: 'tardanza', personaId: 2, persona: 'Beto Soto', fechas: ['2027-03-03'])
              ..['motivo'] = 'Tráfico',
            eventoJson(
              tipo: 'horas_extra',
              personaId: 3,
              persona: 'Carla Paz',
              fechas: ['2027-03-04', '2027-03-05'],
              horaInicio: '22:00',
              horaFin: '01:00',
            ),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    // En la cuadrícula, quien no es el propio se ve con su nombre; las horas extra cruzan a dos fechas.
    expect(find.text('Ana Ruiz'), findsOneWidget);
    expect(find.text('Beto Soto'), findsOneWidget);
    expect(find.text('Carla Paz'), findsNWidgets(2));

    await _tocar(tester, _dia(2));
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Ausencia')), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    await _tocar(tester, _dia(3));
    expect(find.text('Motivo: Tráfico'), findsOneWidget);
    expect(find.text('1 persona fuera'), findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    // Mismo texto de horas en las dos fechas.
    for (final d in [4, 5]) {
      await _tocar(tester, _dia(d));
      expect(find.text('Horas extra · 22:00 – 01:00'), findsOneWidget, reason: 'día $d');
      expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Nadie fuera')), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();
    }
  });

  testWidgets('mi_ausencia_dice_mi_ausencia', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(tipo: 'ausencia', persona: 'Yo Misma', fechas: ['2027-03-02'], esMio: true),
            eventoJson(tipo: 'tardanza', personaId: 5, persona: 'Yo Misma', fechas: ['2027-03-03'], esMio: true),
            eventoJson(tipo: 'horas_extra', personaId: 5, persona: 'Yo Misma', fechas: ['2027-03-04'], esMio: true),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    expect(find.text('Mi ausencia'), findsOneWidget);
    expect(find.text('Mi tardanza'), findsOneWidget);
    expect(find.text('Mis horas extra'), findsOneWidget);
    expect(find.text('Yo Misma'), findsNothing);
  });

  testWidgets('leyenda_con_los_tipos_nuevos', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'));
    for (final texto in ['Vacaciones', 'Permiso', 'Ausencia', 'Tardanza', 'Horas extra', 'Feriado']) {
      expect(find.text(texto), findsOneWidget, reason: texto);
    }
  });
}
