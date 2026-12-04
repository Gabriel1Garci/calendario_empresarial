// Pruebas de las correcciones finales de la pantalla Horas extra: el formulario limpia lo anterior antes de validar,
// sus mensajes son regiones vivas, la separación entre campos, la lista vacía a todo el ancho y el diálogo de
// desglose en el árbol de accesibilidad.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/horas_extra/dialogo_desglose.dart';
import 'package:app/horas_extra/horas_extra_api.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_horas_extra.dart';

const _mensajeDeError = 'Solo se registran horas que ya ocurrieron.';

void main() {
  testWidgets('un_nuevo_intento_limpia_el_exito_anterior_antes_de_validar', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra());
    await llenar(tester, inicio: '17:00', fin: '20:00');
    await tocar(tester, botonRegistrarHorasExtra());
    expect(find.text('Registro guardado.'), findsOneWidget);

    // El formulario quedó vacío: al registrar de nuevo falla la validación y el éxito anterior ya no debe verse.
    await tocar(tester, botonRegistrarHorasExtra());
    expect(find.text('Elige una fecha'), findsOneWidget);
    expect(find.text('Registro guardado.'), findsNothing);
  });

  testWidgets('un_nuevo_intento_limpia_el_error_anterior_antes_de_validar', (tester) async {
    final red = RedHorasExtra(
      alRegistrar: (_) async => respuestaJson({'error': 'fecha_futura', 'mensaje': _mensajeDeError}, 400),
    );
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '17:00', fin: '20:00');
    await tocar(tester, botonRegistrarHorasExtra());
    expect(find.text(_mensajeDeError), findsOneWidget);

    // Con la casilla marcada el total pasa de 24 horas: falla la validación y el error de la API ya no debe verse.
    await tocar(tester, casillaDiaSiguiente());
    await tocar(tester, botonRegistrarHorasExtra());
    expect(find.text('El registro no puede pasar de 24 horas.'), findsOneWidget);
    expect(find.text(_mensajeDeError), findsNothing);
  });

  testWidgets('los_mensajes_del_formulario_son_regiones_vivas', (tester) async {
    final semantica = tester.ensureSemantics();
    final red = RedHorasExtra(
      alRegistrar: (_) async => respuestaJson({'error': 'fecha_futura', 'mensaje': _mensajeDeError}, 400),
    );
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '17:00', fin: '20:00');
    await tocar(tester, botonRegistrarHorasExtra());

    expect(tester.getSemantics(find.text(_mensajeDeError)).getSemanticsData().flagsCollection.isLiveRegion, isTrue);
    semantica.dispose();
  });

  testWidgets('los_campos_van_separados_16_px', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra());
    final campos = [find.widgetWithText(TextFormField, 'Fecha'), desplegableInicio(), desplegableFin()];
    for (var i = 0; i < campos.length - 1; i++) {
      await tester.ensureVisible(campos[i]);
      final separacion = tester.getRect(campos[i + 1]).top - tester.getRect(campos[i]).bottom;
      expect(separacion, greaterThanOrEqualTo(16), reason: 'entre el campo $i y el ${i + 1}');
    }
  });

  testWidgets('la_lista_vacia_ocupa_todo_el_ancho_como_la_tabla', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra(mias: [horasExtraJson()]));
    final conTabla = tester.getSize(find.ancestor(of: find.byType(DataTable), matching: find.byType(Card)).first).width;
    await tester.pumpWidget(const SizedBox());

    await abrirHorasExtra(tester, RedHorasExtra());
    final vacia = tester.getSize(
      find.ancestor(of: find.text('Aún no hay registros.'), matching: find.byType(Card)).first,
    );
    expect(vacia.width, conTabla);
  });

  testWidgets('el_titulo_y_el_horario_del_desglose_estan_en_el_arbol_de_accesibilidad', (tester) async {
    final semantica = tester.ensureSemantics();
    final registro = HorasExtra.fromJson(horasExtraJson(estado: 'confirmada'));
    await tester.pumpWidget(MaterialApp(home: DialogoDesglose(registro: registro)));
    await tester.pumpAndSettle();

    expect(find.bySemanticsLabel('Desglose de horas extra'), findsOneWidget);
    expect(find.bySemanticsLabel(registro.textoDeHorario), findsOneWidget);
    semantica.dispose();
  });
}
