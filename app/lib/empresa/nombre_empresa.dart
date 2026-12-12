// Patrón Estado observable (Riverpod) con valor de respaldo: `nombreEmpresaProvider` entrega el nombre de la empresa
// (barra, login y pestaña) y nunca queda en error, para que la marca siempre tenga un texto que mostrar.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

/// Texto que se muestra si el pedido falla, la respuesta es inesperada o el nombre está vacío.
const nombreEmpresaDeRespaldo = 'Gestio Libre';

/// Nombre de la empresa según `GET /api/empresa` (no pide sesión). Para que RRHH vea el cambio al guardar los
/// parámetros de planilla basta con invalidar este proveedor.
final nombreEmpresaProvider = FutureProvider<String>((ref) async {
  // Cliente propio, sin el aviso de "sesión vencida": un fallo de este pedido jamás debe cerrar la sesión.
  final api = ClienteApi(cliente: ref.watch(httpClienteProvider));
  try {
    final respuesta = await api.get('/empresa') as Map<String, dynamic>;
    final nombre = (respuesta['nombre'] as String).trim();
    return nombre.isEmpty ? nombreEmpresaDeRespaldo : nombre;
  } catch (_) {
    return nombreEmpresaDeRespaldo;
  }
});
