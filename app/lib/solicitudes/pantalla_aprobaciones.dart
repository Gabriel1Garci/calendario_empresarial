// Widget de presentación: pantalla Aprobaciones solo con las pestañas. Cada pestaña es una bandeja con su propio
// estado y su cantidad pendiente; las listas se piden al entrar para poder mostrar los contadores.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../horas_extra/bandeja_horas_extra.dart';
import '../incidencias/bandeja_incidencias.dart';
import '../navegacion/barra_superior.dart';
import '../tema/bandeja_base.dart';
import 'bandeja.dart';
import 'bandeja_solicitudes.dart';

/// Pantalla *Aprobaciones*: vacaciones y permisos, horas extra y, solo para RRHH, ausencias y tardanzas.
class PantallaAprobaciones extends ConsumerWidget {
  const PantallaAprobaciones({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final esRrhh = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol == 'rrhh'));
    // La llave rehace las pestañas (y su controlador) cuando el rol cambia y con él la cantidad de pestañas.
    return MarcoPantalla(
      cuerpo: _Pestanas(key: ValueKey(esRrhh), esRrhh: esRrhh),
    );
  }
}

class _Pestanas extends ConsumerStatefulWidget {
  final bool esRrhh;

  const _Pestanas({super.key, required this.esRrhh});

  @override
  ConsumerState<_Pestanas> createState() => _EstadoPestanas();
}

class _EstadoPestanas extends ConsumerState<_Pestanas> with SingleTickerProviderStateMixin {
  late final TabController _controlador = TabController(length: widget.esRrhh ? 3 : 2, vsync: this);

  @override
  void dispose() {
    _controlador.dispose();
    super.dispose();
  }

  /// "Horas extra (2)", o solo "Horas extra" mientras carga o si falló.
  String _rotulo(String nombre, AsyncValue<List<Object?>> estado) {
    final cantidad = cantidadPendiente(estado);
    return cantidad == null ? nombre : '$nombre ($cantidad)';
  }

  @override
  Widget build(BuildContext context) {
    final solicitudes = _rotulo('Vacaciones y permisos', ref.watch(bandejaProvider));
    final horasExtra = _rotulo('Horas extra', ref.watch(bandejaHorasExtraProvider));
    final incidencias = widget.esRrhh ? _rotulo('Ausencias y tardanzas', ref.watch(bandejaIncidenciasProvider)) : null;
    return Column(
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: TabBar(
            controller: _controlador,
            isScrollable: true,
            tabAlignment: TabAlignment.start,
            tabs: [
              Tab(text: solicitudes),
              Tab(text: horasExtra),
              if (incidencias != null) Tab(text: incidencias),
            ],
          ),
        ),
        Expanded(
          child: TabBarView(
            controller: _controlador,
            // Sin deslizar entre pestañas: el gesto horizontal es de las tablas anchas.
            physics: const NeverScrollableScrollPhysics(),
            children: [
              const BandejaSolicitudes(),
              const BandejaHorasExtraVista(),
              if (incidencias != null) const BandejaIncidenciasVista(),
            ],
          ),
        ),
      ],
    );
  }
}
