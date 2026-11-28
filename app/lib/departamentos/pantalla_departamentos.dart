// Widget de presentación: tabla de departamentos con sus acciones (editar, límites, horario).
// Tras cada acción pide la lista de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'departamentos_api.dart';
import 'dialogo_horario.dart';
import 'dialogo_limites.dart';
import 'formulario_departamento.dart';
import 'lista_departamentos.dart';

class PantallaDepartamentos extends ConsumerWidget {
  const PantallaDepartamentos({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final departamentos = ref.watch(listaDepartamentosProvider);
    return MarcoPantalla(
      cuerpo: departamentos.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('No se pudo cargar la lista de departamentos.'),
              const SizedBox(height: 12),
              TextButton(
                onPressed: () => ref.read(listaDepartamentosProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
        ),
        data: (lista) => _Contenido(departamentos: lista),
      ),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<Departamento> departamentos;

  const _Contenido({required this.departamentos});

  /// Abre un diálogo y, si guardó algo (`true`), recarga la lista.
  Future<void> _abrirYRecargar(BuildContext context, WidgetRef ref, Widget dialogo) async {
    final guardo = await showDialog<bool>(context: context, builder: (_) => dialogo);
    if (guardo != true) return;
    await ref.read(listaDepartamentosProvider.notifier).recargar();
  }

  DataRow _fila(BuildContext context, WidgetRef ref, Departamento departamento) {
    return DataRow(
      cells: [
        DataCell(Text(departamento.nombre)),
        DataCell(Text(departamento.supervisor?.nombreCompleto ?? 'Sin supervisor')),
        DataCell(Text('${departamento.limitePorDia}')),
        DataCell(Text('${departamento.limitePorHora}')),
        DataCell(Text(departamento.horario.resumen)),
        DataCell(Text('${departamento.cantidadPersonas}')),
        DataCell(
          Center(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => _abrirYRecargar(context, ref, FormularioDepartamento(departamento: departamento)),
                  child: const Text('Editar'),
                ),
                const SizedBox(width: 8),
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => _abrirYRecargar(context, ref, DialogoLimites(departamento: departamento)),
                  child: const Text('Límites'),
                ),
                const SizedBox(width: 8),
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => _abrirYRecargar(context, ref, DialogoHorario(departamento: departamento)),
                  child: const Text('Horario'),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text('Departamentos', style: Theme.of(context).textTheme.headlineSmall),
              FilledButton(
                style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                onPressed: () => _abrirYRecargar(context, ref, const FormularioDepartamento()),
                child: const Text('Nuevo departamento'),
              ),
            ],
          ),
          const SizedBox(height: 16),
          Card(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: DataTable(
                columnSpacing: 28,
                horizontalMargin: 20,
                columns: const [
                  DataColumn(label: Text('Nombre')),
                  DataColumn(label: Text('Supervisor')),
                  DataColumn(label: Text('Límite por día')),
                  DataColumn(label: Text('Límite por hora')),
                  DataColumn(label: Text('Horario')),
                  DataColumn(label: Text('Personas')),
                  DataColumn(headingRowAlignment: MainAxisAlignment.center, label: Text('Acciones')),
                ],
                rows: [for (final departamento in departamentos) _fila(context, ref, departamento)],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
