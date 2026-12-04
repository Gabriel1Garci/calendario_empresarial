// Patrón Adaptador (importación condicional) sobre `package:web`: crea un Blob, un enlace con `download` y lo pulsa.

import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'guardar_archivo.dart';

/// Crea el guardador del navegador (descarga con Blob y enlace).
GuardarArchivo crearGuardarArchivo() => _GuardarArchivoWeb();

class _GuardarArchivoWeb implements GuardarArchivo {
  @override
  Future<void> guardar(String nombre, List<int> bytes, String tipoMime) async {
    final blob = web.Blob([Uint8List.fromList(bytes).toJS].toJS, web.BlobPropertyBag(type: tipoMime));
    final direccion = web.URL.createObjectURL(blob);
    final enlace = web.document.createElement('a') as web.HTMLAnchorElement
      ..href = direccion
      ..download = nombre
      ..style.display = 'none';
    web.document.body!.append(enlace);
    enlace.click();
    enlace.remove();
    // Safari y Firefox leen el Blob después del clic: se libera con retraso para no abortar la descarga.
    Timer(const Duration(seconds: 30), () => web.URL.revokeObjectURL(direccion));
  }
}
