// Widget de presentación: tres pestañas (tipos de permiso, motivos y recargos de horas extra).
// Tras cada acción invalida la lista para pedirla de nuevo a la API y mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../navegacion/barra_superior.dart';
import '../planilla/planilla_api.dart';
import '../tema/tema.dart';
import 'catalogos_api.dart';
import 'formulario_catalogo.dart';
import 'formulario_parametros_planilla.dart';
import 'formulario_recargos.dart';

class PantallaCatalogos extends StatelessWidget {
  const PantallaCatalogos({super.key});

  @override
  Widget build(BuildContext context) {
    return DefaultTabController(
      length: 4,
      child: MarcoPantalla(
        cuerpo: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
              child: Align(
                alignment: Alignment.centerLeft,
                child: Text('Catálogos', style: Theme.of(context).textTheme.headlineSmall),
              ),
            ),
            const TabBar(
              isScrollable: true,
              tabAlignment: TabAlignment.start,
              tabs: [
                Tab(text: 'Tipos de permiso'),
                Tab(text: 'Motivos de ausencia y tardanza'),
                Tab(text: 'Recargos de horas extra'),
                Tab(text: 'Parámetros de planilla'),
              ],
            ),
            const Expanded(
              child: TabBarView(
                children: [_PestanaTiposPermiso(), _PestanaMotivos(), _PestanaRecargos(), _PestanaParametrosPlanilla()],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Espera, error con "Reintentar" o contenido, igual para las tres pestañas.
Widget _segunEstado<T>(
  AsyncValue<T> valor,
  VoidCallback reintentar,
  String mensajeDeError,
  Widget Function(T datos) alTenerDatos,
) {
  return valor.when(
    loading: () => const Center(child: CircularProgressIndicator()),
    error: (_, _) => Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(mensajeDeError),
          const SizedBox(height: 12),
          TextButton(onPressed: reintentar, child: const Text('Reintentar')),
        ],
      ),
    ),
    data: alTenerDatos,
  );
}

/// Cabecera de una pestaña con lista: botón para agregar y la tabla debajo.
class _PestanaConTabla extends StatelessWidget {
  final String textoBotonAgregar;
  final VoidCallback alAgregar;
  final Widget tabla;

  const _PestanaConTabla({required this.textoBotonAgregar, required this.alAgregar, required this.tabla});

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          FilledButton(
            style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
            onPressed: alAgregar,
            child: Text(textoBotonAgregar),
          ),
          const SizedBox(height: 16),
          Card(
            child: SingleChildScrollView(scrollDirection: Axis.horizontal, child: tabla),
          ),
        ],
      ),
    );
  }
}

/// Abre un diálogo y, si guardó algo (`true`), pide la lista de nuevo.
Future<void> _abrirYRecargar(BuildContext context, Widget dialogo, VoidCallback recargar) async {
  final guardo = await showDialog<bool>(context: context, builder: (_) => dialogo);
  if (guardo == true) recargar();
}

class _PestanaTiposPermiso extends ConsumerWidget {
  const _PestanaTiposPermiso();

  DataRow _fila(BuildContext context, WidgetRef ref, TipoPermiso tipo) {
    return DataRow(
      cells: [
        DataCell(Text(tipo.nombre)),
        DataCell(Text(tipo.conGocePorDefecto ? 'Con goce' : 'Sin goce')),
        DataCell(Text(tipo.activo ? 'Activo' : 'Inactivo')),
        DataCell(
          OutlinedButton(
            style: estiloBotonRecuadroEditar(),
            onPressed: () => _abrirYRecargar(
              context,
              FormularioCatalogo(
                titulo: 'Editar tipo de permiso',
                nombreInicial: tipo.nombre,
                conGoceInicial: tipo.conGocePorDefecto,
                activoInicial: tipo.activo,
                guardar: (nombre, conGoce, activo) =>
                    ref.read(catalogosApiProvider).editarTipoPermiso(tipo.id, nombre, conGoce, activo),
              ),
              () => ref.invalidate(tiposPermisoProvider),
            ),
            child: const Text('Editar'),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return _segunEstado(
      ref.watch(tiposPermisoProvider),
      () => ref.invalidate(tiposPermisoProvider),
      'No se pudo cargar la lista de tipos de permiso.',
      (tipos) => _PestanaConTabla(
        textoBotonAgregar: 'Agregar tipo de permiso',
        alAgregar: () => _abrirYRecargar(
          context,
          FormularioCatalogo(
            titulo: 'Agregar tipo de permiso',
            conGoceInicial: false,
            guardar: (nombre, conGoce, _) => ref.read(catalogosApiProvider).crearTipoPermiso(nombre, conGoce),
          ),
          () => ref.invalidate(tiposPermisoProvider),
        ),
        tabla: DataTable(
          columnSpacing: 28,
          horizontalMargin: 20,
          columns: const [
            DataColumn(label: Text('Nombre')),
            DataColumn(label: Text('Por defecto')),
            DataColumn(label: Text('Estado')),
            DataColumn(label: Text('Acciones')),
          ],
          rows: [for (final tipo in tipos) _fila(context, ref, tipo)],
        ),
      ),
    );
  }
}

class _PestanaMotivos extends ConsumerWidget {
  const _PestanaMotivos();

  DataRow _fila(BuildContext context, WidgetRef ref, Motivo motivo) {
    return DataRow(
      cells: [
        DataCell(Text(motivo.nombre)),
        DataCell(Text(motivo.activo ? 'Activo' : 'Inactivo')),
        DataCell(
          OutlinedButton(
            style: estiloBotonRecuadroEditar(),
            onPressed: () => _abrirYRecargar(
              context,
              FormularioCatalogo(
                titulo: 'Editar motivo',
                nombreInicial: motivo.nombre,
                activoInicial: motivo.activo,
                guardar: (nombre, _, activo) => ref.read(catalogosApiProvider).editarMotivo(motivo.id, nombre, activo),
              ),
              () => ref.invalidate(motivosProvider),
            ),
            child: const Text('Editar'),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return _segunEstado(
      ref.watch(motivosProvider),
      () => ref.invalidate(motivosProvider),
      'No se pudo cargar la lista de motivos.',
      (motivos) => _PestanaConTabla(
        textoBotonAgregar: 'Agregar motivo',
        alAgregar: () => _abrirYRecargar(
          context,
          FormularioCatalogo(
            titulo: 'Agregar motivo',
            guardar: (nombre, _, _) => ref.read(catalogosApiProvider).crearMotivo(nombre),
          ),
          () => ref.invalidate(motivosProvider),
        ),
        tabla: DataTable(
          columnSpacing: 28,
          horizontalMargin: 20,
          columns: const [
            DataColumn(label: Text('Nombre')),
            DataColumn(label: Text('Estado')),
            DataColumn(label: Text('Acciones')),
          ],
          rows: [for (final motivo in motivos) _fila(context, ref, motivo)],
        ),
      ),
    );
  }
}

class _PestanaRecargos extends ConsumerWidget {
  const _PestanaRecargos();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return _segunEstado(
      ref.watch(recargosProvider),
      () => ref.invalidate(recargosProvider),
      'No se pudo cargar la configuración de recargos.',
      (valores) => SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: FormularioRecargos(valores: valores),
      ),
    );
  }
}

class _PestanaParametrosPlanilla extends ConsumerWidget {
  const _PestanaParametrosPlanilla();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return _segunEstado(
      ref.watch(parametrosPlanillaProvider),
      () => ref.invalidate(parametrosPlanillaProvider),
      'No se pudieron cargar los parámetros de planilla.',
      (valores) => SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: FormularioParametrosPlanilla(valores: valores),
      ),
    );
  }
}
