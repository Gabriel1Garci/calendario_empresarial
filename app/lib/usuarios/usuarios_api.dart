// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/usuarios` y
// entrega objetos `UsuarioAdmin` en vez de JSON suelto, para que las pantallas no conozcan las rutas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

/// Usuario tal como lo ve el administrador (`UsuarioPublico` de la API).
class UsuarioAdmin {
  final int id;
  final String nombre;
  final String apellido;
  final String cedula;
  final String correo;
  final String rol;

  /// Departamento al que pertenece, o `null` si no tiene.
  final int? departamentoId;

  /// Fecha en formato `YYYY-MM-DD`, o `null` si aún no se registra.
  final String? fechaIngreso;

  /// Se guarda como texto: la API (rust_decimal) lo envía como cadena y así no se pierden decimales.
  final String? salarioMensual;
  final bool bloqueado;
  final bool activo;

  const UsuarioAdmin({
    required this.id,
    required this.nombre,
    required this.apellido,
    required this.cedula,
    required this.correo,
    required this.rol,
    required this.departamentoId,
    required this.fechaIngreso,
    required this.salarioMensual,
    required this.bloqueado,
    required this.activo,
  });

  factory UsuarioAdmin.fromJson(Map<String, dynamic> json) => UsuarioAdmin(
        id: json['id'] as int,
        nombre: json['nombre'] as String,
        apellido: json['apellido'] as String,
        cedula: json['cedula'] as String,
        correo: json['correo'] as String,
        rol: json['rol'] as String,
        departamentoId: json['departamento_id'] as int?,
        fechaIngreso: json['fecha_ingreso'] as String?,
        // Acepta cadena ("1500.00") o número (1500.5) por si la API cambia de formato.
        salarioMensual: json['salario_mensual']?.toString(),
        bloqueado: json['bloqueado'] as bool,
        activo: json['activo'] as bool,
      );

  String get nombreCompleto => '$nombre $apellido';
}

/// Página de usuarios devuelta por `GET /api/usuarios?pagina=N&por_pagina=M`.
class PaginaUsuarios {
  final List<UsuarioAdmin> usuarios;
  final int pagina;
  final int porPagina;
  final int total;
  final int totalPaginas;

  const PaginaUsuarios({
    required this.usuarios,
    required this.pagina,
    required this.porPagina,
    required this.total,
    required this.totalPaginas,
  });

  factory PaginaUsuarios.fromJson(Map<String, dynamic> json) {
    final lista = (json['usuarios'] as List<dynamic>)
        .map((u) => UsuarioAdmin.fromJson(u as Map<String, dynamic>))
        .toList();
    return PaginaUsuarios(
      usuarios: lista,
      pagina: json['pagina'] as int,
      porPagina: json['por_pagina'] as int,
      total: json['total'] as int,
      totalPaginas: json['total_paginas'] as int,
    );
  }
}

class UsuariosApi {
  final ClienteApi _api;

  UsuariosApi(this._api);

  Future<PaginaUsuarios> listar({int pagina = 1, int porPagina = 20}) async {
    final json = await _api.get('/usuarios?pagina=$pagina&por_pagina=$porPagina') as Map<String, dynamic>;
    return PaginaUsuarios.fromJson(json);
  }

  Future<UsuarioAdmin> crear(Map<String, dynamic> datos) async =>
      UsuarioAdmin.fromJson(await _api.post('/usuarios', datos) as Map<String, dynamic>);

  Future<UsuarioAdmin> editar(int id, Map<String, dynamic> cambios) async =>
      UsuarioAdmin.fromJson(await _api.put('/usuarios/$id', cambios) as Map<String, dynamic>);

  Future<void> desactivar(int id) => _api.post('/usuarios/$id/desactivar');

  Future<void> activar(int id) => _api.post('/usuarios/$id/activar');

  Future<void> desbloquear(int id) => _api.post('/usuarios/$id/desbloquear');

  Future<void> asignarContrasenaTemporal(int id, String contrasena) =>
      _api.post('/usuarios/$id/contrasena-temporal', {'contrasena_temporal': contrasena});
}

/// Punto único para obtener la API de usuarios; las pruebas sustituyen el cliente de red por debajo.
final usuariosApiProvider = Provider<UsuariosApi>((ref) => UsuariosApi(ref.watch(clienteApiProvider)));
