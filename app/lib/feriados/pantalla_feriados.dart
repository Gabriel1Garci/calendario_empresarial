// Widget de presentación: feriados de un año (selector año actual ± 1) con sus acciones.
// Tras cada acción invalida la lista para pedirla de nuevo a la API y mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'feriados_api.dart';
import 'formulario_feriado.dart';

class PantallaFeriados extends ConsumerStatefulWidget {
  const PantallaFeriados({super.key});

  @override
  ConsumerState<PantallaFeriados> createState() => _EstadoPantallaFeriados();
}

class _EstadoPantallaFeriados extends ConsumerState<PantallaFeriados> {
  final int _anioActual = DateTime.now().year;
  late int _anio = _anioActual;

  /// Mensaje si falló "Desactivar/Activar", que no tiene diálogo donde mostrarlo.
  String? _errorDeAccion;

  Future<void> _abrirYRecargar(Widget dialogo) async {
    final guardo = await showDialog<bool>(context: context, builder: (_) => dialogo);
    if (guardo != true) return;
    setState(() => _errorDeAccion = null);
    ref.invalidate(listaFeriadosProvider(_anio));
  }

  /// Envía la misma fecha (la mostrada), nombre y repetición con `activo` invertido.
  Future<void> _cambiarEstado(Feriado feriado) async {
    try {
      await ref
          .read(feriadosApiProvider)
          .editar(
            feriado.id,
            fecha: feriado.fecha,
            nombre: feriado.nombre,
            activo: !feriado.activo,
            recurrente: feriado.recurrente,
          );
      if (mounted) setState(() => _errorDeAccion = null);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _errorDeAccion = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _errorDeAccion = mensajeSinConexion);
    }
    if (!mounted) return;
    ref.invalidate(listaFeriadosProvider(_anio));
  }

  DataRow _fila(Feriado feriado) {
    return DataRow(
      cells: [
        DataCell(Text(fechaParaPersonas(feriado.fecha))),
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(feriado.nombre),
              if (feriado.recurrente) ...[const SizedBox(width: 8), const Chip(label: Text('Cada año'))],
            ],
          ),
        ),
        DataCell(Text(feriado.precargado ? 'Precargado' : 'Agregado por RRHH')),
        DataCell(Text(feriado.activo ? 'Activo' : 'Inactivo')),
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              OutlinedButton(
                style: estiloBotonRecuadroEditar(),
                onPressed: () => _abrirYRecargar(FormularioFeriado(feriado: feriado, anio: _anio)),
                child: const Text('Editar'),
              ),
              const SizedBox(width: 8),
              OutlinedButton(
                style: feriado.activo ? estiloBotonRecuadroPeligro() : estiloBotonRecuadroEditar(),
                onPressed: () => _cambiarEstado(feriado),
                child: Text(feriado.activo ? 'Desactivar' : 'Activar'),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _tabla(List<Feriado> feriados) {
    return Card(
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: DataTable(
          columnSpacing: 28,
          horizontalMargin: 20,
          columns: const [
            DataColumn(label: Text('Fecha')),
            DataColumn(label: Text('Nombre')),
            DataColumn(label: Text('Origen')),
            DataColumn(label: Text('Estado')),
            DataColumn(label: Text('Acciones')),
          ],
          rows: [for (final feriado in feriados) _fila(feriado)],
        ),
      ),
    );
  }

  Widget _contenido(AsyncValue<List<Feriado>> feriados) {
    return feriados.when(
      loading: () => const Padding(
        padding: EdgeInsets.all(32),
        child: Center(child: CircularProgressIndicator()),
      ),
      error: (_, _) => Center(
        child: Column(
          children: [
            const Text('No se pudo cargar la lista de feriados.'),
            const SizedBox(height: 12),
            TextButton(onPressed: () => ref.invalidate(listaFeriadosProvider(_anio)), child: const Text('Reintentar')),
          ],
        ),
      ),
      data: _tabla,
    );
  }

  @override
  Widget build(BuildContext context) {
    final feriados = ref.watch(listaFeriadosProvider(_anio));
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text('Feriados', style: Theme.of(context).textTheme.headlineSmall),
                FilledButton(
                  style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                  onPressed: () => _abrirYRecargar(FormularioFeriado(anio: _anio)),
                  child: const Text('Agregar feriado'),
                ),
              ],
            ),
            const SizedBox(height: 16),
            DropdownButton<int>(
              value: _anio,
              items: [
                for (final anio in [_anioActual - 1, _anioActual, _anioActual + 1])
                  DropdownMenuItem(value: anio, child: Text('Año $anio')),
              ],
              onChanged: (anio) => setState(() {
                _anio = anio ?? _anio;
                _errorDeAccion = null;
              }),
            ),
            if (_errorDeAccion != null)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(_errorDeAccion!, style: TextStyle(color: Theme.of(context).colorScheme.error)),
              ),
            const SizedBox(height: 16),
            _contenido(feriados),
          ],
        ),
      ),
    );
  }
}
