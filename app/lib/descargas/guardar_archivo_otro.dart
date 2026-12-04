// Implementación para plataformas sin navegador: aún no hay descarga de escritorio.

import 'guardar_archivo.dart';

GuardarArchivo crearGuardarArchivo() => _GuardarArchivoNoDisponible();

class _GuardarArchivoNoDisponible implements GuardarArchivo {
  @override
  Future<void> guardar(String nombre, List<int> bytes, String tipoMime) =>
      throw UnsupportedError('Guardar archivos no está disponible en esta plataforma.');
}
