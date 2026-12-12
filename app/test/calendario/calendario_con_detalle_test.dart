// Pruebas de `CalendarioConDetalle` montado solo, con la cuadrícula del mes de marzo de 2027:
// en ancho el detalle va en un panel al lado (sin diálogo), sin día elegido invita a elegir uno,
// si no cabe abre el diálogo (con la frontera exacta del ancho), el día elegido se marca y el panel se desplaza.

import 'dart:ui' show Tristate;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/calendario/calendario_api.dart';
import 'package:app/calendario/calendario_con_detalle.dart';
import 'package:app/calendario/detalle_dia.dart';
import 'package:app/calendario/vista_mes.dart';
import 'package:app/tema/tema.dart';

import 'apoyo_calendario.dart';

final _marzo = DateTime(2027, 3, 1);

Finder _dia(int dia) => find.byKey(ValueKey('dia-2027-03-${dia.toString().padLeft(2, '0')}'));

CalendarioEquipo _calendarioCon(List<Map<String, Object?>> eventos) =>
    CalendarioEquipo.fromJson(respuestaJson(eventos: eventos));

/// Guarda el día elegido como lo haría la pantalla que lo usa.
class _Anfitrion extends StatefulWidget {
  final CalendarioEquipo calendario;
  final DateTime? inicial;

  const _Anfitrion({required this.calendario, this.inicial});

  @override
  State<_Anfitrion> createState() => _EstadoAnfitrion();
}

class _EstadoAnfitrion extends State<_Anfitrion> {
  late DateTime? _elegido = widget.inicial;

  @override
  Widget build(BuildContext context) {
    return CalendarioConDetalle(
      calendario: widget.calendario,
      diaElegido: _elegido,
      alElegirDia: (dia) => setState(() => _elegido = dia),
      cuadricula: (alElegirDia, diaMarcado) =>
          VistaMes(mes: _marzo, calendario: widget.calendario, alElegirDia: alElegirDia, diaElegido: diaMarcado),
    );
  }
}

/// Con `ancho` el widget recibe exactamente ese ancho (la ventana es más grande); sin él, el de la ventana menos 48.
Future<void> _abrir(
  WidgetTester tester,
  CalendarioEquipo calendario, {
  required Size tamano,
  DateTime? inicial,
  double? ancho,
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      theme: temaGestio(),
      home: Scaffold(
        body: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Align(
            alignment: Alignment.topLeft,
            child: SizedBox(
              width: ancho,
              child: _Anfitrion(calendario: calendario, inicial: inicial),
            ),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> _tocar(WidgetTester tester, Finder finder) async {
  await tester.ensureVisible(finder);
  await tester.tap(finder);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('en pantalla ancha el detalle va al lado y no abre diálogo', (tester) async {
    final semantica = tester.ensureSemantics();
    await _abrir(tester, _calendarioCon([eventoJson()]), tamano: const Size(1600, 1000));

    await _tocar(tester, _dia(2));

    final panel = find.bySemanticsLabel('Detalle del día');
    expect(panel, findsOneWidget);
    expect(find.descendant(of: find.byType(DetalleDia), matching: find.text('Ana Ruiz')), findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);
    semantica.dispose();
  });

  testWidgets('sin día elegido invita a elegir uno', (tester) async {
    await _abrir(tester, _calendarioCon([eventoJson()]), tamano: const Size(1600, 1000));

    expect(find.text('Elige un día para ver quién está fuera.'), findsOneWidget);
  });

  testWidgets('si no cabe abre el diálogo', (tester) async {
    final semantica = tester.ensureSemantics();
    await _abrir(tester, _calendarioCon([eventoJson()]), tamano: const Size(1000, 900));

    await _tocar(tester, _dia(2));

    expect(find.byType(AlertDialog), findsOneWidget);
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Ana Ruiz')), findsOneWidget);
    expect(find.bySemanticsLabel('Detalle del día'), findsNothing);
    semantica.dispose();
  });

  testWidgets('justo en el ancho mínimo con panel hay panel y con 1 px menos abre el diálogo', (tester) async {
    const anchoConPanel = anchoMinimoCuadricula + separacionPanel + anchoPanelDetalle;
    final calendario = _calendarioCon([eventoJson()]);

    await _abrir(tester, calendario, tamano: const Size(1600, 1000), ancho: anchoConPanel);
    await _tocar(tester, _dia(2));
    expect(find.byKey(const ValueKey('panel-detalle-dia')), findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);

    await tester.pumpWidget(const SizedBox());
    await _abrir(tester, calendario, tamano: const Size(1600, 1000), ancho: anchoConPanel - 1);
    expect(find.byKey(const ValueKey('panel-detalle-dia')), findsNothing);
    await _tocar(tester, _dia(2));
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('con panel el día tocado queda marcado y el anterior no', (tester) async {
    final semantica = tester.ensureSemantics();
    await _abrir(tester, _calendarioCon([eventoJson()]), tamano: const Size(1600, 1000));
    bool marcado(int dia) =>
        tester.getSemantics(_dia(dia)).getSemanticsData().flagsCollection.isSelected == Tristate.isTrue;
    Border? borde(int dia) {
      final material = tester.widget<Material>(find.descendant(of: _dia(dia), matching: find.byType(Material)).first);
      return material.shape as Border?;
    }

    await _tocar(tester, _dia(2));
    expect(marcado(2), isTrue);
    expect(borde(2)!.top.color, colorPrimario);

    await _tocar(tester, _dia(3));
    expect(marcado(3), isTrue);
    expect(marcado(2), isFalse);
    expect(borde(2), isNull);
    semantica.dispose();
  });

  testWidgets('sin panel (diálogo) ningún día queda marcado', (tester) async {
    final semantica = tester.ensureSemantics();
    await _abrir(tester, _calendarioCon([eventoJson()]), tamano: const Size(1000, 900));

    await _tocar(tester, _dia(2));
    await tester.tap(find.widgetWithText(TextButton, 'Cerrar'), warnIfMissed: false);
    await tester.pumpAndSettle();

    expect(tester.getSemantics(_dia(2)).getSemanticsData().flagsCollection.isSelected == Tristate.isTrue, isFalse);
    semantica.dispose();
  });

  testWidgets('el panel se desplaza con 40 personas', (tester) async {
    final calendario = _calendarioCon([
      for (var i = 0; i < 40; i++) eventoJson(personaId: i + 1, persona: 'Persona numero $i'),
    ]);
    await _abrir(tester, calendario, tamano: const Size(1600, 1000));

    await _tocar(tester, _dia(2));

    final panel = find.byKey(const ValueKey('panel-detalle-dia'));
    final alturaPanel = tester.getSize(panel).height;
    final alturaCuadricula = tester.getSize(find.byType(VistaMes)).height;
    expect(alturaPanel, lessThanOrEqualTo(alturaCuadricula));
    expect(alturaPanel, lessThanOrEqualTo(altoMaximoPanelMes));
    final ultima = find.text('Persona numero 39');
    await tester.scrollUntilVisible(
      ultima,
      200,
      scrollable: find.descendant(of: panel, matching: find.byType(Scrollable)),
    );
    expect(ultima, findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
