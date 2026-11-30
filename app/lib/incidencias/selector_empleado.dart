// Widget de presentación con estado: busca empleados en `/api/empleados` (por nombre o cédula) y deja elegir uno.
// Cada búsqueda lleva un número; si responde una anterior más lenta, se descarta para no pintar resultados viejos.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../empleados/empleados_api.dart';
import '../tema/campo_aislado.dart';

/// Resultados que se piden por búsqueda.
const _resultadosPorBusqueda = 10;

class SelectorEmpleado extends ConsumerStatefulWidget {
  /// Empleado ya elegido, o `null` si aún no hay.
  final Empleado? elegido;
  final ValueChanged<Empleado?> alCambiar;

  /// Mensaje de validación que muestra el formulario (por ejemplo "Elige un empleado").
  final String? error;

  const SelectorEmpleado({super.key, required this.elegido, required this.alCambiar, this.error});

  @override
  ConsumerState<SelectorEmpleado> createState() => _EstadoSelectorEmpleado();
}

class _EstadoSelectorEmpleado extends ConsumerState<SelectorEmpleado> {
  final _texto = TextEditingController();
  List<Empleado> _resultados = const [];
  String? _errorDeBusqueda;
  int _ultimaBusqueda = 0;

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  Future<void> _buscar(String texto) async {
    final numero = ++_ultimaBusqueda;
    final buscado = texto.trim();
    if (buscado.isEmpty) {
      setState(() {
        _resultados = const [];
        _errorDeBusqueda = null;
      });
      return;
    }
    try {
      final pagina = await ref.read(empleadosApiProvider).listar(porPagina: _resultadosPorBusqueda, buscar: buscado);
      if (!mounted || numero != _ultimaBusqueda) return;
      setState(() {
        _resultados = pagina.empleados;
        _errorDeBusqueda = null;
      });
    } on ErrorApi catch (error) {
      if (mounted && numero == _ultimaBusqueda) setState(() => _errorDeBusqueda = error.mensaje);
    } catch (_) {
      if (mounted && numero == _ultimaBusqueda) setState(() => _errorDeBusqueda = mensajeSinConexion);
    }
  }

  void _elegir(Empleado empleado) {
    _ultimaBusqueda++;
    setState(() => _resultados = const []);
    widget.alCambiar(empleado);
  }

  void _cambiar() {
    _texto.clear();
    widget.alCambiar(null);
  }

  @override
  Widget build(BuildContext context) {
    final colorError = Theme.of(context).colorScheme.error;
    final elegido = widget.elegido;
    if (elegido != null) {
      return Row(
        children: [
          Expanded(child: Text('Registrando para ${elegido.nombreCompleto}')),
          TextButton(onPressed: _cambiar, child: const Text('Cambiar')),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        CampoAislado(
          etiqueta: 'Buscar empleado',
          controlador: _texto,
          alCambiar: _buscar,
          icono: const Icon(Icons.search),
        ),
        if (_errorDeBusqueda != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(_errorDeBusqueda!, style: TextStyle(color: colorError)),
          ),
        for (final empleado in _resultados)
          ListTile(
            dense: true,
            title: Text(empleado.nombreCompleto),
            subtitle: Text(empleado.cedula),
            onTap: () => _elegir(empleado),
          ),
        if (widget.error != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(widget.error!, style: TextStyle(color: colorError)),
          ),
      ],
    );
  }
}
