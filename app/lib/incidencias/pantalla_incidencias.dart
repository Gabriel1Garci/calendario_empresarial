// Widget de presentación: pantalla Ausencias y tardanzas. Arriba el título; debajo, el formulario y el panel
// "Cómo funciona" (dos columnas en pantallas anchas, una en las angostas); después el historial y, solo para el
// supervisor, lo de su departamento en solo lectura.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../navegacion/barra_superior.dart';
import 'formulario_incidencia.dart';
import 'mis_incidencias.dart';
import 'panel_como_funciona.dart';
import 'tabla_incidencias.dart';

/// Desde este ancho el formulario y el panel van lado a lado (2/3 y 1/3).
const _anchoDosColumnas = 900.0;

/// Pantalla *Ausencias y tardanzas*. `hoy` solo lo fijan las pruebas; en la app es el día actual.
class PantallaIncidencias extends ConsumerStatefulWidget {
  final DateTime? hoy;

  const PantallaIncidencias({super.key, this.hoy});

  @override
  ConsumerState<PantallaIncidencias> createState() => _EstadoPantallaIncidencias();
}

class _EstadoPantallaIncidencias extends ConsumerState<PantallaIncidencias> {
  /// Clave global: el formulario conserva lo escrito al pasar de dos columnas a una al cambiar el tamaño.
  final _claveFormulario = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final rol = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol));
    final esRrhh = rol == 'rrhh';
    final formulario = FormularioIncidencia(key: _claveFormulario, hoy: widget.hoy ?? DateTime.now(), esRrhh: esRrhh);
    final panel = PanelComoFunciona(esRrhh: esRrhh);
    final tema = Theme.of(context);
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Ausencias y tardanzas', style: tema.textTheme.headlineSmall),
            const SizedBox(height: 4),
            Text('Registra una falta o una tardanza y consulta cómo quedó.', style: tema.textTheme.bodyMedium),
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
            if (rol == 'supervisor') ...[
              const SizedBox(height: 24),
              Text('De mi departamento', style: tema.textTheme.titleMedium),
              const SizedBox(height: 12),
              const _DelDepartamento(),
            ],
          ],
        ),
      ),
    );
  }
}

/// Mensaje de error de una sección con su botón para volver a pedirla.
class _ErrorConReintento extends StatelessWidget {
  final String mensaje;
  final VoidCallback alReintentar;

  const _ErrorConReintento({required this.mensaje, required this.alReintentar});

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Flexible(child: Text(mensaje)),
      const SizedBox(width: 12),
      TextButton(onPressed: alReintentar, child: const Text('Reintentar')),
    ],
  );
}

/// Historial de la persona; si falla, solo esta sección muestra el error y el formulario sigue disponible.
class _Historial extends ConsumerWidget {
  const _Historial();

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(misIncidenciasProvider)
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => _ErrorConReintento(
          mensaje: 'No se pudo cargar el historial.',
          alReintentar: () => ref.read(misIncidenciasProvider.notifier).recargar(),
        ),
        data: (lista) => TablaIncidencias(incidencias: lista, textoVacio: 'Aún no hay registros.'),
      );
}

/// Lo que registró el departamento del supervisor, solo lectura; sus fallos no afectan al resto.
class _DelDepartamento extends ConsumerWidget {
  const _DelDepartamento();

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(incidenciasDelDepartamentoProvider)
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => _ErrorConReintento(
          mensaje: 'No se pudo cargar lo de tu departamento.',
          alReintentar: () => ref.invalidate(incidenciasDelDepartamentoProvider),
        ),
        data: (lista) => TablaIncidencias(
          incidencias: lista,
          mostrarPersona: true,
          textoVacio: 'Nadie de tu departamento ha registrado nada.',
        ),
      );
}
