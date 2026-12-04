// Patrón Puerto (interfaz) + selección por plataforma: la app pide "guardar este archivo" sin saber cómo.
// En el navegador se descarga con un Blob y un enlace; en otras plataformas todavía no existe (UnsupportedError).
// Las pruebas reemplazan el provider por un falso que solo recuerda lo pedido.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'guardar_archivo_otro.dart' if (dart.library.js_interop) 'guardar_archivo_web.dart';

/// Puerto para entregar un archivo a la persona (descarga); cada plataforma lo implementa a su manera.
abstract class GuardarArchivo {
  /// Entrega `bytes` a la persona como un archivo llamado `nombre` (por ejemplo, para descargarlo).
  Future<void> guardar(String nombre, List<int> bytes, String tipoMime);
}

/// Punto único para guardar archivos; en el navegador usa la implementación web.
final guardarArchivoProvider = Provider<GuardarArchivo>((ref) => crearGuardarArchivo());
