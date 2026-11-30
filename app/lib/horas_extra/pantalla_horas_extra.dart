// Widget de presentación: pantalla Horas extra. Arriba el título; debajo, el formulario y el panel "Cómo funciona"
// (dos columnas en pantallas anchas, una en las angostas); después el historial de la persona.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../navegacion/barra_superior.dart';
import '../tema/error_con_reintento.dart';
import '../tema/panel_reglas.dart';
import 'formulario_horas_extra.dart';
import 'mis_horas_extra.dart';
import 'reglas_horas_extra.dart';
import 'tabla_horas_extra.dart';

/// Desde este ancho el formulario y el panel van lado a lado (2/3 y 1/3).
const _anchoDosColumnas = 900.0;

/// Pantalla *Horas extra*. `hoy` solo lo fijan las pruebas; en la app es el día actual.
class PantallaHorasExtra extends ConsumerStatefulWidget {
  final DateTime? hoy;

  const PantallaHorasExtra({super.key, this.hoy});

  @override
  ConsumerState<PantallaHorasExtra> createState() => _EstadoPantallaHorasExtra();
}

class _EstadoPantallaHorasExtra extends ConsumerState<PantallaHorasExtra> {
  /// Clave global: el formulario conserva lo escrito al pasar de dos columnas a una al cambiar el tamaño.
  final _claveFormulario = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final esSupervisor = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol)) == 'supervisor';
    final formulario = FormularioHorasExtra(key: _claveFormulario, hoy: widget.hoy ?? DateTime.now());
    final panel = PanelReglas(reglas: reglasDeHorasExtra(esSupervisor: esSupervisor));
    final tema = Theme.of(context);
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Horas extra', style: tema.textTheme.headlineSmall),
            const SizedBox(height: 4),
            Text('Registra las horas que trabajaste de más y consulta cómo quedaron.', style: tema.textTheme.bodyMedium),
            const SizedBox(height: 16),
            LayoutBuilder(
              builder: (context, restricciones) => restricciones.maxWidth >= _anchoDosColumnas
                  ? Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Expanded(flex: 2, child: formulario),
                        const SizedBox(width: 24),
                        Expanded(child: panel),
                      ],
                    )
                  : Column(children: [formulario, const SizedBox(height: 16), panel]),
            ),
            const SizedBox(height: 24),
            Text('Mis registros', style: tema.textTheme.titleMedium),
            const SizedBox(height: 12),
            const _Historial(),
          ],
        ),
      ),
    );
  }
}

/// Historial de la persona; si falla, solo esta sección muestra el error y el formulario sigue disponible.
class _Historial extends ConsumerWidget {
  const _Historial();

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(misHorasExtraProvider)
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => ErrorConReintento(
          mensaje: 'No se pudo cargar el historial.',
          alReintentar: () => ref.read(misHorasExtraProvider.notifier).recargar(),
        ),
        data: (lista) => TablaHorasExtra(registros: lista, textoVacio: 'Aún no hay registros.'),
      );
}
