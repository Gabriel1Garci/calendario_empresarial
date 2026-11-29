// Widget de presentación: tabla de empleados con su saldo de vacaciones (solo RRHH). Permite buscar,
// ajustar el saldo y completar los datos laborales. Tras cada acción pide la lista de nuevo a la API.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'barra_paginacion_empleados.dart';
import 'dialogo_ajuste_saldo.dart';
import 'dialogo_datos_laborales.dart';
import 'empleados_api.dart';
import 'lista_empleados.dart';
import 'tabla_empleados.dart';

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

  /// Se aplica con Enter; el texto escrito se conserva aunque la tabla se recargue.
  /// `container: true` le da su propio nodo de accesibilidad: sin él, la tarjeta se fusiona con el campo
  /// y el lector de pantalla encuentra toda la tabla dentro de "Buscar".
  Widget _campoBuscar() => Semantics(
    container: true,
    child: TextField(
      controller: _busqueda,
      textInputAction: TextInputAction.search,
      onSubmitted: (texto) => ref.read(listaEmpleadosProvider.notifier).buscar(texto),
      decoration: const InputDecoration(labelText: 'Buscar', prefixIcon: Icon(Icons.search)),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final idDeLaSesion = ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    final pagina = widget.pagina;
    final tema = Theme.of(context);
    return SingleChildScrollView(
      padding: const EdgeInsets.all(24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            'Empleados',
            style: tema.textTheme.displaySmall?.copyWith(
              fontSize: 36,
              fontWeight: FontWeight.w800,
              color: colorPrimario,
            ),
          ),
          const SizedBox(height: 4),
          Text('Consulta el saldo de vacaciones y completa los datos laborales.', style: tema.textTheme.bodyLarge),
          const SizedBox(height: 24),
          Card(
            margin: EdgeInsets.zero,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                // Cabecera de la tarjeta: el buscador a la derecha (ocupa todo el ancho si no cabe).
                Padding(
                  padding: const EdgeInsets.all(20),
                  child: Align(
                    alignment: Alignment.centerRight,
                    child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 360), child: _campoBuscar()),
                  ),
                ),
                TablaEmpleados(
                  empleados: pagina.empleados,
                  idDeLaSesion: idDeLaSesion,
                  alAbrirDatosLaborales: (empleado) => _abrir(DialogoDatosLaborales(empleado: empleado)),
                  alAbrirAjusteSaldo: (empleado) => _abrir(DialogoAjusteSaldo(empleado: empleado)),
                ),
                // Si la barra no cabe (pantallas angostas), se desplaza en horizontal.
                SingleChildScrollView(scrollDirection: Axis.horizontal, child: BarraPaginacionEmpleados(pagina: pagina)),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
