// Pruebas de los ajustes visuales de la pantalla Calendario frente a Stitch: posiciones, franja de color,
// barra de desplazamiento en angosto y semántica del filtro. Se comprueba lo medible (posición y semántica).

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/calendario/encabezado_calendario.dart';
import 'package:app/calendario/estilo_evento.dart';
import 'package:app/calendario/etiqueta_evento.dart';
import 'package:app/calendario/leyenda.dart';

import 'apoyo_calendario.dart';

Finder _dia(int dia, {int mes = 3, int anio = 2027}) =>
    find.byKey(ValueKey('dia-$anio-${mes.toString().padLeft(2, '0')}-${dia.toString().padLeft(2, '0')}'));

void main() {
  testWidgets('los_iconos_de_la_celda_quedan_en_el_borde_derecho', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          feriados: [
            {'fecha': '2027-03-01', 'nombre': 'Feriado de prueba'},
          ],
          eventos: [
            eventoJson(fechas: ['2027-03-04'], esMio: true),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    for (final (dia, icono) in [(1, Icons.flag), (4, Icons.beach_access)]) {
      final celda = tester.getRect(_dia(dia));
      final marca = tester.getRect(find.descendant(of: _dia(dia), matching: find.byIcon(icono)));
      // El relleno de la celda es de 8: el icono llega hasta ahí por la derecha.
      expect(marca.right, closeTo(celda.right - 8, 0.5), reason: 'día $dia');
    }
    // Y el número sigue a la izquierda.
    final numero = tester.getRect(find.descendant(of: _dia(4), matching: find.text('4')));
    expect(numero.left, closeTo(tester.getRect(_dia(4)).left + 8, 0.5));
  });

  testWidgets('la_leyenda_se_alinea_al_borde_derecho_de_la_tarjeta', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'), tamano: const Size(1280, 900));

    final encabezado = tester.getRect(find.byType(EncabezadoCalendario));
    final leyenda = tester.getRect(find.byType(Leyenda));
    expect(leyenda.right, closeTo(encabezado.right, 0.5));
    expect(leyenda.left, greaterThan(encabezado.left + 300), reason: 'queda a la derecha, no a media fila');
  });

  testWidgets('la_etiqueta_de_evento_lleva_una_franja_izquierda_de_3_px_del_color_del_tipo', (tester) async {
    final red = clienteCalendario(
      'colaborador',
      alCalendario: (_) async => respuestaHttp(
        respuestaJson(
          eventos: [
            eventoJson(),
            eventoJson(tipo: 'permiso_dia', personaId: 8, persona: 'Beto Soto'),
          ],
        ),
      ),
    );
    await abrirCalendario(tester, red);

    for (final tipo in ['vacaciones', 'permiso_dia']) {
      final franja = find.descendant(
        of: find.byType(EtiquetaEvento),
        matching: find.byWidgetPredicate((w) {
          if (w is! DecoratedBox || w.decoration is! BoxDecoration) return false;
          final borde = (w.decoration as BoxDecoration).border;
          return borde is Border &&
              borde.left.width == 3 &&
              borde.left.color == estiloDeTipo(tipo).texto &&
              (w.decoration as BoxDecoration).borderRadius == null;
        }),
      );
      expect(franja, findsWidgets, reason: tipo);
    }
  });

  testWidgets('las_filas_del_mes_no_son_demasiado_altas', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'));
    expect(tester.getSize(_dia(4)).height, lessThanOrEqualTo(120));
  });

  testWidgets('en_angosto_hay_barra_visible_y_arranca_mostrando_la_columna_de_hoy', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'), tamano: const Size(360, 800));

    final barra = tester.widget<Scrollbar>(find.byType(Scrollbar));
    expect(barra.thumbVisibility, isTrue);
    // Hoy (miércoles 10) queda dentro de la pantalla sin tocar nada.
    final hoy = tester.getRect(_dia(10));
    expect(hoy.left, greaterThanOrEqualTo(0));
    expect(hoy.right, lessThanOrEqualTo(360));
    // La barra no tapa la última fila: hay aire bajo ella dentro del área desplazable.
    final ultima = tester.getRect(_dia(31));
    final area = tester.getRect(find.byType(Scrollbar));
    expect(area.bottom, greaterThanOrEqualTo(ultima.bottom + 8));
  });

  testWidgets('en_ancho_no_hay_barra_de_desplazamiento', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'), tamano: const Size(1280, 900));
    expect(find.byType(Scrollbar), findsNothing);
  });

  testWidgets('en_angosto_la_semana_tambien_arranca_en_la_columna_de_hoy', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'), tamano: const Size(360, 800));
    await tester.tap(find.text('Semana'));
    await tester.pumpAndSettle();

    final hoy = tester.getRect(_dia(10));
    expect(hoy.left, greaterThanOrEqualTo(0));
    expect(hoy.right, lessThanOrEqualTo(360));
  });

  testWidgets('los_dias_de_otro_mes_se_atenuan_al_60_por_ciento', (tester) async {
    await abrirCalendario(tester, clienteCalendario('colaborador'));
    expect(find.byWidgetPredicate((w) => w is Opacity && w.opacity == 0.6), findsWidgets);
    expect(find.byWidgetPredicate((w) => w is Opacity && w.opacity == 0.45), findsNothing);
  });

  testWidgets('el_filtro_de_departamento_es_su_propio_boton_accesible', (tester) async {
    final semantica = tester.ensureSemantics();
    await abrirCalendario(tester, clienteCalendario('rrhh', departamentos: [departamentoJson(1, 'Compras')]));

    final nodo = tester.getSemantics(find.byType(DropdownButtonFormField<int?>));
    expect(nodo.label, contains('Departamento'));
    expect(nodo.label, isNot(contains('Calendario')));
    expect(nodo.label, isNot(contains('Quién está fuera')));
    semantica.dispose();
  });
}
