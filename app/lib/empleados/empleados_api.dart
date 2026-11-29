// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/empleados` (solo RRHH) y entrega objetos
// `Empleado` y `PaginaEmpleados` en vez de JSON suelto, para que las pantallas no conozcan las rutas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../saldo/saldo_api.dart';

/// Persona que pide días (activa, con rol colaborador, supervisor o RRHH) con su saldo.
class Empleado {
  final int id;
  final String nombreCompleto;
  final String cedula;
  final String rol;

  /// Nombre del departamento, o `null` si no tiene.
  final String? departamento;

  /// `YYYY-MM-DD`, o `null` si RRHH aún no la registra.
  final String? fechaIngreso;

  /// Decimal en texto (por ejemplo "1500.00"), o `null` si no se registra.
  final String? salarioMensual;
  final SaldoDias saldo;

  const Empleado({
    required this.id,
    required this.nombreCompleto,
    required this.cedula,
    required this.rol,
    required this.departamento,
    required this.fechaIngreso,
    required this.salarioMensual,
    required this.saldo,
  });

  factory Empleado.fromJson(Map<String, dynamic> json) => Empleado(
    id: json['id'] as int,
    nombreCompleto: json['nombre_completo'] as String,
    cedula: json['cedula'] as String,
    rol: json['rol'] as String,
    departamento: (json['departamento'] as Map<String, dynamic>?)?['nombre'] as String?,
    fechaIngreso: json['fecha_ingreso'] as String?,
    // Acepta texto ("1500.00") o número por si la API cambia de formato.
    salarioMensual: json['salario_mensual']?.toString(),
    saldo: SaldoDias.fromJson(json['saldo'] as Map<String, dynamic>),
  );
}

/// Página de empleados devuelta por `GET /api/empleados`.
class PaginaEmpleados {
  final List<Empleado> empleados;
  final int pagina;
  final int porPagina;
  final int total;
  final int totalPaginas;

  const PaginaEmpleados({
    required this.empleados,
    required this.pagina,
    required this.porPagina,
    required this.total,
    required this.totalPaginas,
  });

  factory PaginaEmpleados.fromJson(Map<String, dynamic> json) => PaginaEmpleados(
    empleados: (json['empleados'] as List<dynamic>).map((e) => Empleado.fromJson(e as Map<String, dynamic>)).toList(),
    pagina: json['pagina'] as int,
    porPagina: json['por_pagina'] as int,
    total: json['total'] as int,
    totalPaginas: json['total_paginas'] as int,
  );
}

class EmpleadosApi {
  final ClienteApi _api;

  EmpleadosApi(this._api);

  /// `buscar` filtra por nombre, apellido o cédula; vacío o `null` no filtra.
  Future<PaginaEmpleados> listar({int pagina = 1, int porPagina = 20, String? buscar}) async {
    final consulta = {
      'pagina': '$pagina',
      'por_pagina': '$porPagina',
      if (buscar != null && buscar.isNotEmpty) 'buscar': buscar,
    };
    final json = await _api.get('/empleados?${Uri(queryParameters: consulta).query}') as Map<String, dynamic>;
    return PaginaEmpleados.fromJson(json);
  }

  /// Saldo e historial de ajustes de un empleado.
  Future<DetalleSaldo> detalle(int id) async =>
      DetalleSaldo.fromJson(await _api.get('/empleados/$id') as Map<String, dynamic>);

  /// Agrega un ajuste (positivo suma, negativo resta). `dias` va como texto con punto decimal.
  Future<DetalleSaldo> ajustar(int id, {required String dias, required String motivo}) async => DetalleSaldo.fromJson(
    await _api.post('/empleados/$id/ajustes', {'dias': dias, 'motivo': motivo}) as Map<String, dynamic>,
  );

  /// Solo se envían los datos que cambiaron.
  Future<void> cambiarDatosLaborales(int id, {String? fechaIngreso, String? salarioMensual}) =>
      _api.put('/empleados/$id/datos-laborales', {'fecha_ingreso': ?fechaIngreso, 'salario_mensual': ?salarioMensual});
}

/// Punto único para obtener la API de empleados; las pruebas sustituyen el cliente de red por debajo.
final empleadosApiProvider = Provider<EmpleadosApi>((ref) => EmpleadosApi(ref.watch(clienteApiProvider)));
