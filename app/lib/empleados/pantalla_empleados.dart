// Widget de presentación: tabla de empleados con su saldo de vacaciones (solo RRHH). Permite buscar,
// ajustar el saldo y completar los datos laborales. Tras cada acción pide la lista de nuevo a la API.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'barra_paginacion_empleados.dart';
import 'dialogo_ajuste_saldo.dart';
import 'dialogo_datos_laborales.dart';
import 'empleados_api.dart';
import 'lista_empleados.dart';

class PantallaEmpleados extends ConsumerWidget {
  const PantallaEmpleados({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final empleados = ref.watch(listaEmpleadosProvider);
    return MarcoPantalla(
      cuerpo: empleados.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('No se pudo cargar la lista de empleados.'),
              const SizedBox(height: 12),
              TextButton(
                onPressed: () => ref.read(listaEmpleadosProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
        ),
        data: (pagina) => _Contenido(pagina: pagina),
      ),
    );
  }
}

/// Con estado solo para conservar lo escrito en "Buscar" cuando la tabla se recarga.
class _Contenido extends ConsumerStatefulWidget {
  final PaginaEmpleados pagina;

  const _Contenido({required this.pagina});

  @override
  ConsumerState<_Contenido> createState() => _EstadoContenido();
}

class _EstadoContenido extends ConsumerState<_Contenido> {
  late final _busqueda = TextEditingController(text: ref.read(listaEmpleadosProvider.notifier).busqueda);

  @override
  void dispose() {
    _busqueda.dispose();
    super.dispose();
  }

  /// Abre un diálogo y, si guardó algo (`true`), recarga la lista para mostrar el saldo real.
  Future<void> _abrir(Widget dialogo) async {
    final guardo = await showDialog<bool>(context: context, builder: (_) => dialogo);
    if (guardo != true) return;
    await ref.read(listaEmpleadosProvider.notifier).recargar();
  }

  DataRow _fila(Empleado empleado, int? idDeLaSesion) {
    final saldo = empleado.saldo;
    final colorError = Theme.of(context).colorScheme.error;
    return DataRow(cells: [
      DataCell(Text(empleado.nombreCompleto)),
      DataCell(Text(empleado.cedula)),
      DataCell(Text(empleado.departamento ?? '—')),
      DataCell(Text(empleado.fechaIngreso == null ? '—' : fechaParaPersonas(DateTime.parse(empleado.fechaIngreso!)))),
      DataCell(Text(empleado.salarioMensual ?? '—')),
      DataCell(Text(saldo.disponibles, style: saldo.esNegativo ? TextStyle(color: colorError) : null)),
      DataCell(Text(saldo.tomados)),
      DataCell(Text(saldo.enTramite)),
      DataCell(
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            // Los datos laborales propios los cambia el Administrador (la API también lo impide).
            if (empleado.id != idDeLaSesion) ...[
              OutlinedButton(
                style: estiloBotonRecuadroEditar(),
                onPressed: () => _abrir(DialogoDatosLaborales(empleado: empleado)),
                child: const Text('Datos laborales'),
              ),
              const SizedBox(width: 8),
            ],
            OutlinedButton(
              style: estiloBotonRecuadroEditar(),
              onPressed: () => _abrir(DialogoAjusteSaldo(empleado: empleado)),
              child: const Text('Ajustar saldo'),
            ),
          ],
        ),
      ),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final idDeLaSesion = ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    final pagina = widget.pagina;
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('Empleados', style: Theme.of(context).textTheme.headlineSmall),
          const SizedBox(height: 16),
          SizedBox(
            width: 360,
            child: TextField(
              controller: _busqueda,
              textInputAction: TextInputAction.search,
              onSubmitted: (texto) => ref.read(listaEmpleadosProvider.notifier).buscar(texto),
              decoration: const InputDecoration(labelText: 'Buscar', prefixIcon: Icon(Icons.search)),
            ),
          ),
          const SizedBox(height: 16),
          // La tarjeta se ajusta al ancho real de la tabla, igual que en Usuarios.
          Card(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  DataTable(
                    columnSpacing: 28,
                    horizontalMargin: 20,
                    columns: const [
                      DataColumn(label: Text('Nombre')),
                      DataColumn(label: Text('Cédula')),
                      DataColumn(label: Text('Departamento')),
                      DataColumn(label: Text('Ingreso')),
                      DataColumn(label: Text('Salario')),
                      DataColumn(label: Text('Disponibles')),
                      DataColumn(label: Text('Tomados')),
                      DataColumn(label: Text('En trámite')),
                      DataColumn(label: Text('Acciones')),
                    ],
                    rows: [for (final empleado in pagina.empleados) _fila(empleado, idDeLaSesion)],
                  ),
                  BarraPaginacionEmpleados(pagina: pagina),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
