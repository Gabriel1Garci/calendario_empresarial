// Pruebas de los diálogos de decisión y rechazo: no se cierran mientras envían y, si hubo un error de la API,
// cerrarlos con Esc igual pide recargar la bandeja.

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:app/api/cliente_api.dart';
import 'package:app/solicitudes/dialogo_rechazar.dart';
import 'package:app/tema/dialogo_decision.dart';
import 'package:app/tema/dialogo_protegido.dart';
import 'package:material_ui/material_ui.dart';

const _conflicto = ErrorApi(estado: 409, codigo: 'transicion_invalida', mensaje: 'Ya estaba decidido.');
const _invalido = ErrorApi(estado: 400, codigo: 'motivo_obligatorio', mensaje: 'Motivo inválido.');

/// Abre `dialogo` desde un botón y guarda en `resultado` lo que devuelve al cerrarse.
Future<ResultadoDelDialogo> abrir(WidgetTester tester, Widget dialogo) async {
  final resultado = ResultadoDelDialogo();
  await tester.pumpWidget(
    MaterialApp(
      home: Builder(
        builder: (context) => Scaffold(
          body: TextButton(
            onPressed: () async => resultado.valor = await abrirDialogoProtegido(context, dialogo),
            child: const Text('Abrir'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Abrir'));
  await tester.pumpAndSettle();
  return resultado;
}

class ResultadoDelDialogo {
  bool? valor;
}

Future<void> escape(WidgetTester tester) async {
  await tester.sendKeyEvent(LogicalKeyboardKey.escape);
  await tester.pumpAndSettle();
}

Widget decision(Future<void> Function() accion) =>
    DialogoDecision(titulo: 'Decidir', lineas: const ['Ana'], textoConfirmar: 'Confirmar', accion: accion);

Widget rechazo(Future<void> Function(String) accion) =>
    DialogoRechazar(titulo: 'Rechazar', lineas: const ['Ana'], alRechazar: accion);

void main() {
  testWidgets('decision_no_se_cierra_con_escape_mientras_envia', (tester) async {
    final espera = Completer<void>();
    final resultado = await abrir(tester, decision(() => espera.future));
    await tester.tap(find.text('Confirmar'));
    await tester.pump();
    await escape(tester);
    expect(find.text('Decidir'), findsOneWidget);
    espera.complete();
    await tester.pumpAndSettle();
    expect(find.text('Decidir'), findsNothing);
    expect(resultado.valor, true);
  });

  testWidgets('decision_con_error_de_la_api_y_escape_pide_recargar', (tester) async {
    final resultado = await abrir(tester, decision(() async => throw _conflicto));
    await tester.tap(find.text('Confirmar'));
    await tester.pumpAndSettle();
    expect(find.text('Ya estaba decidido.'), findsOneWidget);
    await escape(tester);
    expect(find.text('Decidir'), findsNothing);
    expect(resultado.valor, true);
  });

  testWidgets('decision_cancelar_no_recarga_y_escape_sin_error_tampoco', (tester) async {
    final resultado = await abrir(tester, decision(() async {}));
    await escape(tester);
    expect(find.text('Decidir'), findsNothing);
    expect(resultado.valor, false);
  });

  testWidgets('rechazo_no_se_cierra_con_escape_mientras_envia', (tester) async {
    final espera = Completer<void>();
    final resultado = await abrir(tester, rechazo((_) => espera.future));
    await tester.enterText(find.byType(TextFormField), 'No se hizo');
    await tester.tap(find.widgetWithText(FilledButton, 'Rechazar'));
    await tester.pump();
    await escape(tester);
    expect(find.widgetWithText(FilledButton, 'Rechazar'), findsOneWidget);
    espera.complete();
    await tester.pumpAndSettle();
    expect(resultado.valor, true);
  });

  testWidgets('rechazo_con_error_de_la_api_y_escape_pide_recargar', (tester) async {
    final resultado = await abrir(tester, rechazo((_) async => throw _invalido));
    await tester.enterText(find.byType(TextFormField), 'No se hizo');
    await tester.tap(find.widgetWithText(FilledButton, 'Rechazar'));
    await tester.pumpAndSettle();
    expect(find.text('Motivo inválido.'), findsOneWidget);
    await escape(tester);
    expect(find.text('Motivo inválido.'), findsNothing);
    expect(resultado.valor, true);
  });

  testWidgets('atras_del_sistema_no_cierra_al_enviar_y_tras_un_error_pide_recargar', (tester) async {
    final espera = Completer<void>();
    var intento = 0;
    final resultado = await abrir(tester, decision(() {
      intento++;
      return intento == 1 ? espera.future : Future<void>.error(_conflicto);
    }));
    await tester.tap(find.text('Confirmar'));
    await tester.pump();
    final aplicacion = tester.state(find.byType(WidgetsApp)) as WidgetsBindingObserver;
    await aplicacion.didPopRoute();
    await tester.pumpAndSettle();
    expect(find.text('Decidir'), findsOneWidget);
    espera.completeError(_conflicto);
    await tester.pumpAndSettle();
    expect(find.text('Ya estaba decidido.'), findsOneWidget);
    await aplicacion.didPopRoute();
    await tester.pumpAndSettle();
    expect(find.text('Decidir'), findsNothing);
    expect(resultado.valor, true);
  });
}
