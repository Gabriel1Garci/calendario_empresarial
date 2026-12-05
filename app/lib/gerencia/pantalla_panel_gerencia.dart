// Widget de presentación: pantalla Panel de Gerencia (Gerencia y RRHH). Fila de cuatro tarjetas con números, fila de
// filtros (Departamento, Año, Mes) y las cinco secciones. Las tarjetas pasan a 2 x 2 en pantallas angostas.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../navegacion/barra_superior.dart';
import '../tema/error_con_reintento.dart';
import 'panel_gerencia.dart';
import 'panel_gerencia_estado.dart';
import 'secciones_panel.dart';

const _nombresDeMes = [
  'Enero',
  'Febrero',
  'Marzo',
  'Abril',
  'Mayo',
  'Junio',
  'Julio',
  'Agosto',
  'Septiembre',
  'Octubre',
  'Noviembre',
  'Diciembre',
];

/// Por debajo de este ancho las tarjetas de números van de dos en dos.
const _anchoParaCuatroTarjetas = 800.0;

/// Años que ofrece el desplegable: cinco hacia atrás desde el de hoy y uno hacia adelante.
const _aniosHaciaAtras = 5;

/// Pantalla Panel de Gerencia.
class PantallaPanelGerencia extends ConsumerWidget {
  const PantallaPanelGerencia({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final panel = ref.watch(panelGerenciaProvider);
    return MarcoPantalla(
      cuerpo: panel.when(
        skipLoadingOnReload: true,
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Padding(
          padding: const EdgeInsets.all(16),
          child: ErrorConReintento(
            mensaje: _mensajeDeError(panel.error),
            alReintentar: () => ref.read(panelGerenciaProvider.notifier).recargar(),
          ),
        ),
        data: (datos) => _CuerpoPanel(datos: datos, recargando: panel.isLoading),
      ),
    );
  }

  /// La API siempre manda un mensaje legible; sin respuesta se avisa con un texto general.
  String _mensajeDeError(Object? error) => error is ErrorApi ? error.mensaje : 'No se pudo cargar el panel.';
}

class _CuerpoPanel extends ConsumerWidget {
  final PanelGerencia datos;
  final bool recargando;

  const _CuerpoPanel({required this.datos, required this.recargando});

  @override
  Widget build(BuildContext context, WidgetRef ref) => ListView(
    padding: const EdgeInsets.all(16),
    children: [
      Text('Panel de Gerencia', style: Theme.of(context).textTheme.headlineSmall),
      const SizedBox(height: 16),
      _FilaDeTarjetas(datos: datos),
      const SizedBox(height: 16),
      _FilaDeFiltros(datos: datos),
      if (recargando) const Padding(padding: EdgeInsets.only(top: 8), child: LinearProgressIndicator()),
      const SizedBox(height: 16),
      SeccionFueraHoy(departamentos: datos.fueraHoy),
      const SizedBox(height: 16),
      SeccionRanking(filas: datos.ranking),
      const SizedBox(height: 16),
      SeccionHorasExtra(filas: datos.horasExtra),
      const SizedBox(height: 16),
      SeccionSaldos(masDe30: datos.saldosMasDe30, negativos: datos.saldosNegativos),
      const SizedBox(height: 16),
      SeccionSolicitudesAntiguas(solicitudes: datos.pendientesAntiguas),
    ],
  );
}

/// Una tarjeta de número: título, cifra grande y, si hace falta, una línea de detalle.
class _TarjetaNumero extends StatelessWidget {
  final String titulo;
  final int numero;
  final String? detalle;

  const _TarjetaNumero({required this.titulo, required this.numero, this.detalle});

  @override
  Widget build(BuildContext context) => Card(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(titulo, style: Theme.of(context).textTheme.labelLarge),
          const SizedBox(height: 8),
          Text('$numero', key: const Key('numero_tarjeta'), style: Theme.of(context).textTheme.headlineMedium),
          if (detalle != null) Text(detalle!, style: Theme.of(context).textTheme.bodySmall),
        ],
      ),
    ),
  );
}

class _FilaDeTarjetas extends StatelessWidget {
  final PanelGerencia datos;

  const _FilaDeTarjetas({required this.datos});

  @override
  Widget build(BuildContext context) {
    final tarjetas = [
      _TarjetaNumero(titulo: 'Fuera hoy', numero: datos.personasFueraHoy),
      _TarjetaNumero(
        titulo: 'Solicitudes pendientes',
        numero: datos.pendientesTotal,
        detalle: '${datos.pendientesMasDe2Dias} con más de 2 días',
      ),
      _TarjetaNumero(titulo: 'Saldo mayor a 30 días', numero: datos.saldosMasDe30.length),
      _TarjetaNumero(titulo: 'Saldo negativo', numero: datos.saldosNegativos.length),
    ];
    return LayoutBuilder(
      builder: (context, restricciones) {
        final porFila = restricciones.maxWidth < _anchoParaCuatroTarjetas ? 2 : 4;
        return Column(
          children: [
            for (var inicio = 0; inicio < tarjetas.length; inicio += porFila)
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [for (final t in tarjetas.skip(inicio).take(porFila)) Expanded(child: t)],
              ),
          ],
        );
      },
    );
  }
}

class _FilaDeFiltros extends ConsumerWidget {
  final PanelGerencia datos;

  const _FilaDeFiltros({required this.datos});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final notificador = ref.read(panelGerenciaProvider.notifier);
    final anioDeHoy = int.parse(datos.hoy.substring(0, 4));
    final anios = {for (var a = anioDeHoy - _aniosHaciaAtras; a <= anioDeHoy + 1; a++) a, datos.periodo.anio}.toList()
      ..sort();
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      children: [
        _Filtro<int?>(
          ancho: 260,
          etiqueta: 'Departamento',
          valor: notificador.departamentoId,
          opciones: [
            const DropdownMenuItem<int?>(value: null, child: Text('Todos los departamentos')),
            for (final d in datos.departamentos)
              DropdownMenuItem<int?>(
                value: d.id,
                child: Text(d.nombre, overflow: TextOverflow.ellipsis),
              ),
          ],
          alCambiar: notificador.elegirDepartamento,
        ),
        _Filtro<int>(
          ancho: 140,
          etiqueta: 'Año',
          valor: datos.periodo.anio,
          opciones: [for (final a in anios) DropdownMenuItem(value: a, child: Text('$a'))],
          alCambiar: (a) => notificador.elegirAnio(a!),
        ),
        _Filtro<int>(
          ancho: 180,
          etiqueta: 'Mes',
          valor: datos.periodo.mes,
          opciones: [for (var m = 1; m <= 12; m++) DropdownMenuItem(value: m, child: Text(_nombresDeMes[m - 1]))],
          alCambiar: (m) => notificador.elegirMes(m!),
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
        // La clave con el valor hace que el campo se reconstruya cuando el valor llega de la API.
        key: ValueKey('$etiqueta-$valor'),
        initialValue: valor,
        isExpanded: true,
        decoration: InputDecoration(labelText: etiqueta, isDense: true),
        items: opciones,
        onChanged: alCambiar,
      ),
    ),
  );
}
