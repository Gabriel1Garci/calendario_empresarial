// Implementación para el navegador: crea un Blob, un enlace con `download` y lo pulsa.

import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'guardar_archivo.dart';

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
    web.URL.revokeObjectURL(direccion);
  }
}
