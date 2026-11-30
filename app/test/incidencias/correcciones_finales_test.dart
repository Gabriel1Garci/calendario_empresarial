// Pruebas de las correcciones finales de Ausencias y tardanzas: el formulario limpia lo anterior antes de validar,
// sus mensajes son regiones vivas, los desplegables tienen su propio nodo, la separación entre campos, la lista vacía
// a todo el ancho y el nombre accesible de la hora de llegada.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'apoyo_incidencias.dart';

const _mensajeDeError = 'Ese día ya está cubierto por tus vacaciones.';

RedIncidencias _redConError() => RedIncidencias(
  alRegistrar: (_) async => respuestaJson({'error': 'dia_ya_cubierto', 'mensaje': _mensajeDeError}, 409),
);

Finder _semanticsContainer() =>
    find.byWidgetPredicate((widget) => widget is Semantics && widget.container, description: 'Semantics(container)');

void main() {
  testWidgets('un_nuevo_intento_limpia_el_exito_anterior_antes_de_validar', (tester) async {
    await abrirIncidencias(tester, RedIncidencias());
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await tocar(tester, botonRegistrar());
    expect(find.text('Registro guardado.'), findsOneWidget);

    await tocar(tester, botonRegistrar());
    expect(find.text('Elige una fecha'), findsWidgets);
    expect(find.text('Registro guardado.'), findsNothing);
  });

  testWidgets('un_nuevo_intento_limpia_el_error_anterior_antes_de_validar', (tester) async {
    await abrirIncidencias(tester, _redConError());
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await tocar(tester, botonRegistrar());
    expect(find.text(_mensajeDeError), findsOneWidget);

    // "Otro" pide un texto que falta: falla la validación y el error de la API ya no debe verse.
    await elegirOpcion(tester, desplegableDeMotivo(), 'Otro');
    await tocar(tester, botonRegistrar());
    expect(find.text('Escribe el motivo'), findsOneWidget);
    expect(find.text(_mensajeDeError), findsNothing);
  });

  testWidgets('los_mensajes_del_formulario_son_regiones_vivas', (tester) async {
    final semantica = tester.ensureSemantics();
    await abrirIncidencias(tester, _redConError());
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await tocar(tester, botonRegistrar());

    expect(tester.getSemantics(find.text(_mensajeDeError)).getSemanticsData().flagsCollection.isLiveRegion, isTrue);
    semantica.dispose();
  });

  testWidgets('los_desplegables_tienen_su_propio_nodo_de_accesibilidad', (tester) async {
    await abrirIncidencias(tester, RedIncidencias(rol: 'rrhh'));
    for (final desplegable in [
      desplegableDeMotivo(),
      find.widgetWithText(DropdownButtonFormField<bool>, 'Registrar para'),
      find.widgetWithText(DropdownButtonFormField<String>, 'Decisión'),
    ]) {
      expect(find.ancestor(of: desplegable, matching: _semanticsContainer()), findsWidgets);
    }
  });

  testWidgets('los_campos_van_separados_16_px', (tester) async {
    await abrirIncidencias(tester, RedIncidencias(rol: 'rrhh'));
    final campos = [
      find.widgetWithText(DropdownButtonFormField<bool>, 'Registrar para'),
      find.widgetWithText(DropdownButtonFormField<String>, 'Decisión'),
      find.widgetWithText(TextFormField, 'Fecha de inicio'),
      find.widgetWithText(TextFormField, 'Fecha final'),
      desplegableDeMotivo(),
      find.widgetWithText(TextFormField, 'Comentario (opcional)'),
    ];
    for (var i = 0; i < campos.length - 1; i++) {
      await tester.ensureVisible(campos[i]);
      final separacion = tester.getRect(campos[i + 1]).top - tester.getRect(campos[i]).bottom;
      expect(separacion, greaterThanOrEqualTo(16), reason: 'entre el campo $i y el ${i + 1}');
    }
  });

  testWidgets('la_lista_vacia_ocupa_todo_el_ancho_como_la_tabla', (tester) async {
    await abrirIncidencias(tester, RedIncidencias(mias: [incidenciaJson()]));
    final conTabla = tester.getSize(find.ancestor(of: find.byType(DataTable), matching: find.byType(Card)).first).width;
    await tester.pumpWidget(const SizedBox());

    await abrirIncidencias(tester, RedIncidencias());
    final vacia = tester.getSize(
      find.ancestor(of: find.text('Aún no hay registros.'), matching: find.byType(Card)).first,
    );
    expect(vacia.width, conTabla);
  });

  testWidgets('la_hora_de_llegada_tiene_un_nombre_accesible_limpio', (tester) async {
    final semantica = tester.ensureSemantics();
    await abrirIncidencias(tester, RedIncidencias());
    await tocar(tester, find.text('Tardanza'));

    final campo = find.widgetWithText(TextFormField, 'Hora de llegada (HH:MM)');
    expect(tester.getSemantics(campo).label, 'Hora de llegada (HH:MM)');
    // La pista (09:30) se mezclaba con el nombre accesible en el navegador: el campo ya no la lleva.
    expect(tester.widget<TextField>(find.descendant(of: campo, matching: find.byType(TextField))).decoration?.hintText, isNull);
    semantica.dispose();
  });
}
