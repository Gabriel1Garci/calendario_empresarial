// Widget de presentación: barra inferior de paginación de la tabla de empleados. Muestra el rango visible,
// el selector de filas por página y Anterior / Siguiente (igual que la de usuarios).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'empleados_api.dart';
import 'lista_empleados.dart';

const _opcionesPorPagina = [10, 20, 50];

class BarraPaginacionEmpleados extends ConsumerWidget {
  final PaginaEmpleados pagina;

  const BarraPaginacionEmpleados({super.key, required this.pagina});

  String _resumen() {
    if (pagina.total == 0) return 'Sin empleados';
    final desde = (pagina.pagina - 1) * pagina.porPagina + 1;
    final hasta = desde + pagina.empleados.length - 1;
    return 'Mostrando $desde–$hasta de ${pagina.total}';
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final notifier = ref.read(listaEmpleadosProvider.notifier);
    final estilo = Theme.of(context).textTheme.bodySmall;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(_resumen(), style: estilo),
          const SizedBox(width: 24),
          Text('Filas:', style: estilo),
          const SizedBox(width: 8),
          DropdownButton<int>(
            value: _opcionesPorPagina.contains(pagina.porPagina) ? pagina.porPagina : 20,
            underline: const SizedBox.shrink(),
            isDense: true,
            items: [
              for (final cantidad in _opcionesPorPagina) DropdownMenuItem(value: cantidad, child: Text('$cantidad')),
            ],
            onChanged: (valor) {
              if (valor != null) notifier.cambiarPorPagina(valor);
            },
          ),
          const SizedBox(width: 24),
          TextButton(
            onPressed: pagina.pagina > 1 ? () => notifier.irAPagina(pagina.pagina - 1) : null,
            child: const Text('Anterior'),
          ),
          const SizedBox(width: 8),
          Text('Página ${pagina.pagina} de ${pagina.totalPaginas}', style: estilo),
          const SizedBox(width: 8),
          TextButton(
            onPressed: pagina.pagina < pagina.totalPaginas ? () => notifier.irAPagina(pagina.pagina + 1) : null,
            child: const Text('Siguiente'),
          ),
        ],
      ),
    );
  }
}
