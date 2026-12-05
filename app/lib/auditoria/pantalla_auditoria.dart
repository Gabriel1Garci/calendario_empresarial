// Widget de presentación: pantalla Auditoría (RRHH y Admin). Título, filtros (Persona, Tipo, Desde, Hasta, Limpiar
// filtros), tabla de eventos y paginación Anterior / Siguiente. Los filtros se aplican al cambiar.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../feriados/feriados_api.dart' show fechaHoraPanama, fechaParaPersonas;
import '../navegacion/barra_superior.dart';
import '../tema/campo_aislado.dart';
import '../tema/error_con_reintento.dart';
import '../tema/tabla_desplazable.dart';
import '../usuarios/roles.dart';
import 'auditoria_api.dart';
import 'consulta_auditoria.dart';
import 'dialogo_detalle_evento.dart';

/// Categoría (código de la API) -> texto que se muestra. El orden es el del desplegable "Tipo".
const nombresDeCategoria = {
  'sesion': 'Sesión',
  'usuarios': 'Usuarios',
  'organizacion': 'Organización',
  'solicitudes': 'Solicitudes',
  'incidencias': 'Ausencias y tardanzas',
  'horas_extra': 'Horas extra',
  'saldo': 'Saldo',
  'planilla': 'Planilla',
};

/// "Otros" se muestra en la tabla pero no se ofrece como filtro.
const _textoOtros = 'Otros';

/// Primer día que ofrece el selector de fechas.
final _primerDiaPosible = DateTime(2000);

/// Pantalla Auditoría.
class PantallaAuditoria extends ConsumerWidget {
  const PantallaAuditoria({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final consulta = ref.watch(consultaAuditoriaProvider);
    return MarcoPantalla(
      cuerpo: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Text('Auditoría', style: Theme.of(context).textTheme.headlineSmall),
          const SizedBox(height: 16),
          const _FiltrosAuditoria(),
          if (consulta.isLoading && consulta.hasValue)
            const Padding(padding: EdgeInsets.only(top: 8), child: LinearProgressIndicator()),
          const SizedBox(height: 16),
          consulta.when(
            skipLoadingOnReload: true,
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (_, _) => ErrorConReintento(
              mensaje: consulta.error is ErrorApi
                  ? (consulta.error as ErrorApi).mensaje
                  : 'No se pudo cargar la auditoría.',
              alReintentar: () => ref.read(consultaAuditoriaProvider.notifier).recargar(),
            ),
            data: (pagina) => _ResultadoAuditoria(pagina: pagina),
          ),
        ],
      ),
    );
  }
}

/// Tabla y paginación, o el aviso de que no hay eventos.
class _ResultadoAuditoria extends ConsumerWidget {
  final PaginaAuditoria pagina;

  const _ResultadoAuditoria({required this.pagina});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (pagina.eventos.isEmpty) return const Text('No hay eventos con estos filtros.');
    final notificador = ref.read(consultaAuditoriaProvider.notifier);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TablaDesplazable(
          columnas: const [
            DataColumn(label: Text('Fecha y hora')),
            DataColumn(label: Text('Acción')),
            DataColumn(label: Text('Tipo')),
            DataColumn(label: Text('Quién')),
            DataColumn(label: Text('A nombre de')),
            DataColumn(label: Text('IP')),
            DataColumn(label: Text('Detalle')),
          ],
          filas: [for (final evento in pagina.eventos) _fila(context, evento)],
        ),
        const SizedBox(height: 8),
        Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            TextButton(
              onPressed: pagina.pagina > 1 ? () => notificador.irAPagina(pagina.pagina - 1) : null,
              child: const Text('Anterior'),
            ),
            const SizedBox(width: 8),
            Text('Página ${pagina.pagina} de ${pagina.totalPaginas}', style: Theme.of(context).textTheme.bodySmall),
            const SizedBox(width: 8),
            TextButton(
              onPressed: pagina.pagina < pagina.totalPaginas ? () => notificador.irAPagina(pagina.pagina + 1) : null,
              child: const Text('Siguiente'),
            ),
          ],
        ),
      ],
    );
  }

  DataRow _fila(BuildContext context, EventoAuditoria evento) => DataRow(
    cells: [
      DataCell(Text(fechaHoraPanama(evento.fechaHora))),
      DataCell(Text(evento.accionTexto)),
      DataCell(Text(nombresDeCategoria[evento.categoria] ?? _textoOtros)),
      DataCell(_celdaQuien(context, evento.actor)),
      DataCell(Text(evento.enNombreDe?.nombreCompleto ?? '')),
      DataCell(Text(evento.ip ?? '')),
      DataCell(
        evento.tieneValores
            ? TextButton(onPressed: () => mostrarDetalleEvento(context, evento), child: const Text('Ver'))
            : const SizedBox.shrink(),
      ),
    ],
  );

  /// Nombre y, debajo, el rol; "Sistema" cuando no hay actor.
  Widget _celdaQuien(BuildContext context, ActorAuditoria? actor) {
    if (actor == null) return const Text('Sistema');
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(actor.nombreCompleto),
        Text(nombresDeRol[actor.rol] ?? actor.rol, style: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }
}

/// Fila de filtros: Persona, Tipo, Desde, Hasta y "Limpiar filtros".
class _FiltrosAuditoria extends ConsumerWidget {
  const _FiltrosAuditoria();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Se observa la consulta para redibujar los filtros cuando cambian.
    ref.watch(consultaAuditoriaProvider);
    final notificador = ref.read(consultaAuditoriaProvider.notifier);
    final personas = ref.watch(personasAuditoriaProvider).value ?? const <PersonaAuditoria>[];
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        _Filtro<int?>(
          ancho: 260,
          etiqueta: 'Persona',
          valor: notificador.personaId,
          opciones: [
            const DropdownMenuItem<int?>(value: null, child: Text('Todas las personas')),
            for (final p in personas)
              DropdownMenuItem<int?>(
                value: p.id,
                child: Text(p.nombreCompleto, overflow: TextOverflow.ellipsis),
              ),
          ],
          alCambiar: notificador.elegirPersona,
        ),
        _Filtro<String?>(
          ancho: 240,
          etiqueta: 'Tipo',
          valor: notificador.tipo,
          opciones: [
            const DropdownMenuItem<String?>(value: null, child: Text('Todos los tipos')),
            for (final c in nombresDeCategoria.entries) DropdownMenuItem<String?>(value: c.key, child: Text(c.value)),
          ],
          alCambiar: notificador.elegirTipo,
        ),
        _CampoDia(
          etiqueta: 'Desde',
          valor: notificador.desde,
          ultimo: notificador.hasta,
          alElegir: notificador.elegirDesde,
        ),
        _CampoDia(
          etiqueta: 'Hasta',
          valor: notificador.hasta,
          primero: notificador.desde,
          alElegir: notificador.elegirHasta,
        ),
        TextButton(
          onPressed: notificador.hayFiltros ? notificador.limpiarFiltros : null,
          child: const Text('Limpiar filtros'),
        ),
      ],
    );
  }
}

/// Desplegable con etiqueta; en un `Semantics` para que se encuentre por su nombre.
class _Filtro<T> extends StatelessWidget {
  final double ancho;
  final String etiqueta;
  final T valor;
  final List<DropdownMenuItem<T>> opciones;
  final void Function(T?) alCambiar;

  const _Filtro({
    required this.ancho,
    required this.etiqueta,
    required this.valor,
    required this.opciones,
    required this.alCambiar,
  });

  @override
  Widget build(BuildContext context) => Semantics(
    label: etiqueta,
    container: true,
    child: SizedBox(
      width: ancho,
      child: DropdownButtonFormField<T>(
        // La clave con el valor y la cantidad de opciones reconstruye el campo al limpiar o al llegar la lista.
        key: ValueKey('$etiqueta-$valor-${opciones.length}'),
        initialValue: valor,
        isExpanded: true,
        decoration: InputDecoration(labelText: etiqueta, isDense: true),
        items: opciones,
        onChanged: alCambiar,
      ),
    ),
  );
}

/// Campo de fecha de solo lectura que abre el selector de fechas, como en el formulario de ausencias.
class _CampoDia extends StatelessWidget {
  final String etiqueta;
  final DateTime? valor;

  /// Límites que impone el otro extremo del rango (Desde no pasa de Hasta, Hasta no es menor que Desde).
  final DateTime? primero;
  final DateTime? ultimo;
  final Future<void> Function(DateTime?) alElegir;

  const _CampoDia({required this.etiqueta, required this.valor, required this.alElegir, this.primero, this.ultimo});

  @override
  Widget build(BuildContext context) {
    final hoy = DateTime.now();
    final tope = DateTime(hoy.year, hoy.month, hoy.day);
    final minimo = primero ?? _primerDiaPosible;
    final maximo = ultimo ?? tope;
    return SizedBox(
      width: 180,
      child: CampoAislado(
        // Con otra clave el campo se recrea y muestra el texto nuevo (al limpiar o al elegir).
        key: ValueKey('$etiqueta-$valor'),
        etiqueta: etiqueta,
        controlador: TextEditingController(text: valor == null ? '' : fechaParaPersonas(valor!)),
        soloLectura: true,
        icono: const Icon(Icons.calendar_today),
        alTocar: () async {
          final inicial = valor ?? (maximo.isBefore(tope) ? maximo : tope);
          final elegida = await showDatePicker(
            context: context,
            initialDate: inicial.isBefore(minimo) ? minimo : inicial,
            firstDate: minimo,
            lastDate: maximo.isBefore(minimo) ? minimo : maximo,
          );
          if (elegida != null) await alElegir(elegida);
        },
      ),
    );
  }
}
