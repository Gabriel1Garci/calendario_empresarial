// Patrón Decorador: protege un diálogo de decisión para que no se cierre mientras envía y para que, si ya hubo un
// error de la API, cerrarlo (Esc, atrás o el botón) pida recargar la bandeja. `abrirDialogoProtegido` lo abre sin
// cierre por la barrera y recoge el aviso de recarga aunque el diálogo se cierre sin resultado (atrás del navegador).

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Aviso compartido entre quien abre el diálogo y el diálogo: `true` si la bandeja debe recargarse.
class _AvisoDeRecarga extends InheritedWidget {
  final ValueNotifier<bool> aviso;

  const _AvisoDeRecarga({required this.aviso, required super.child});

  static ValueNotifier<bool>? de(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_AvisoDeRecarga>()?.aviso;

  @override
  bool updateShouldNotify(_AvisoDeRecarga anterior) => false;
}

/// Abre el diálogo; devuelve `true` si la bandeja debe recargarse (decidió algo o la API devolvió un error).
Future<bool> abrirDialogoProtegido(BuildContext context, Widget dialogo) async {
  final aviso = ValueNotifier(false);
  final recargar = await showDialog<bool>(
    context: context,
    barrierDismissible: false,
    builder: (_) => _AvisoDeRecarga(aviso: aviso, child: dialogo),
  );
  final recargarPorAviso = aviso.value;
  aviso.dispose();
  return recargar == true || recargarPorAviso;
}

/// Envuelve un diálogo: mientras `enviando` no se puede cerrar; si no, cerrar con Esc o atrás pide recargar si
/// `recargarAlCerrar`. Como la barrera no cierra (`barrierDismissible: false`), Esc se atiende aquí.
class DialogoProtegido extends StatelessWidget {
  final bool enviando;

  /// `true` si la API ya respondió con un error: la bandeja ya no está como la mostraba.
  final bool recargarAlCerrar;
  final Widget child;

  const DialogoProtegido({super.key, required this.enviando, required this.recargarAlCerrar, required this.child});

  @override
  Widget build(BuildContext context) {
    final aviso = _AvisoDeRecarga.de(context);
    return PopScope(
      canPop: !enviando,
      onPopInvokedWithResult: (seCerro, resultado) {
        if (seCerro && resultado == null && recargarAlCerrar) aviso?.value = true;
      },
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): () {
            if (!enviando) Navigator.of(context).pop(recargarAlCerrar);
          },
        },
        child: Focus(autofocus: true, skipTraversal: true, child: child),
      ),
    );
  }
}
