// Widget de presentación con estado local (la vista, la fecha y el departamento elegidos): pantalla Calendario.
// Pide los datos del rango visible a `calendarioDelEquipoProvider` y los pinta con `VistaMes` o `VistaSemana`.
// Al cambiar de rango el título cambia de inmediato y, mientras llega la respuesta, solo se ve la espera.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../departamentos/lista_departamentos.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import '../usuarios/roles.dart';
import 'calendario_api.dart';
import 'calendario_del_equipo.dart';
import 'dialogo_dia.dart';
import 'fechas_calendario.dart';
import 'leyenda.dart';
import 'vista_mes.dart';
import 'vista_semana.dart';

/// Ancho máximo del contenido para que en pantallas muy anchas no se estire.
const _anchoMaximo = 1340.0;

/// Por debajo de este ancho el relleno de la tarjeta baja de 32 a 24.
const _anchoMovil = 700.0;

enum _Modo { mes, semana }

class PantallaCalendario extends ConsumerStatefulWidget {
  /// Solo para pruebas: fija qué día es "hoy". Sin él se usa la fecha del equipo.
  final DateTime? hoy;

  const PantallaCalendario({super.key, this.hoy});

  @override
  ConsumerState<PantallaCalendario> createState() => _EstadoPantallaCalendario();
}

class _EstadoPantallaCalendario extends ConsumerState<PantallaCalendario> {
  late final DateTime _hoy = soloFecha(widget.hoy ?? DateTime.now());

  _Modo _modo = _Modo.mes;

  /// Día de referencia: el mes visible es el suyo y la semana visible es la que lo contiene.
  late DateTime _fecha = _hoy;

  /// Último día que se tocó en la cuadrícula; decide qué semana se abre al pasar de Mes a Semana.
  DateTime? _elegido;

  /// `null` es toda la empresa (solo RRHH y Gerencia pueden elegir otro).
  int? _departamentoId;

  /// Rango que se pide a la API según la vista: las semanas completas del mes o la semana.
  ClaveCalendario get _clave {
    final dias = _modo == _Modo.mes ? diasDelMes(_fecha) : diasDeLaSemana(_fecha);
    return claveDeCalendario(dias.first, dias.last, departamentoId: _departamentoId);
  }

  bool _estaEnElMesVisible(DateTime dia) => dia.year == _fecha.year && dia.month == _fecha.month;

  void _anterior() => setState(() {
    _fecha = _modo == _Modo.mes ? mesAnterior(_fecha) : DateTime(_fecha.year, _fecha.month, _fecha.day - 7);
  });

  void _siguiente() => setState(() {
    _fecha = _modo == _Modo.mes ? mesSiguiente(_fecha) : DateTime(_fecha.year, _fecha.month, _fecha.day + 7);
  });

  void _irAHoy() => setState(() {
    _fecha = _hoy;
    _elegido = null;
  });

  /// De Mes a Semana: la semana del día elegido, si no la de hoy (si caen en el mes visible) o la primera del mes.
  /// De Semana a Mes no se mueve nada: el mes es el del día de referencia.
  void _cambiarModo(_Modo nuevo) => setState(() {
    if (nuevo == _Modo.semana && _modo == _Modo.mes) {
      if (_elegido != null && _estaEnElMesVisible(_elegido!)) {
        _fecha = _elegido!;
      } else if (_estaEnElMesVisible(_hoy)) {
        _fecha = _hoy;
      } else {
        _fecha = DateTime(_fecha.year, _fecha.month, 1);
      }
    }
    _modo = nuevo;
  });

  Future<void> _abrirDia(DateTime dia, CalendarioEquipo calendario) {
    _elegido = dia;
    return showDialog<void>(
      context: context,
      builder: (_) => DialogoDia(dia: dia, calendario: calendario),
    );
  }

  @override
  Widget build(BuildContext context) {
    final rol = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol));
    final veTodaLaEmpresa = rolesQueVenTodaLaEmpresa.contains(rol);
    final clave = _clave;
    final angosto = MediaQuery.sizeOf(context).width < _anchoMovil;
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: EdgeInsets.all(angosto ? 16 : 24),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _anchoMaximo),
            child: Card(
              margin: EdgeInsets.zero,
              child: Padding(
                padding: EdgeInsets.all(angosto ? 24 : 32),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _Encabezado(conDiaLleno: _departamentoId != null || !veTodaLaEmpresa),
                    const SizedBox(height: 24),
                    _Barra(
                      titulo: _modo == _Modo.mes ? tituloDeMes(_fecha) : tituloDeSemana(_fecha),
                      semana: _modo == _Modo.semana,
                      alAnterior: _anterior,
                      alSiguiente: _siguiente,
                      alHoy: _irAHoy,
                      alCambiarModo: (semana) => _cambiarModo(semana ? _Modo.semana : _Modo.mes),
                      filtro: veTodaLaEmpresa
                          ? _FiltroDepartamento(
                              elegido: _departamentoId,
                              alCambiar: (id) => setState(() => _departamentoId = id),
                            )
                          : null,
                    ),
                    const SizedBox(height: 16),
                    _Cuerpo(
                      clave: clave,
                      construir: (calendario) => _modo == _Modo.mes
                          ? VistaMes(
                              mes: _fecha,
                              calendario: calendario,
                              hoy: _hoy,
                              alElegirDia: (dia) => _abrirDia(dia, calendario),
                            )
                          : VistaSemana(
                              dia: _fecha,
                              calendario: calendario,
                              hoy: _hoy,
                              alElegirDia: (dia) => _abrirDia(dia, calendario),
                            ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Título de la tarjeta con su icono y la leyenda de colores.
class _Encabezado extends StatelessWidget {
  final bool conDiaLleno;

  const _Encabezado({required this.conDiaLleno});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    final titulo = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            const Icon(Icons.calendar_month, size: 24, color: colorPrimario),
            const SizedBox(width: 8),
            Flexible(
              child: Text(
                'Calendario',
                overflow: TextOverflow.ellipsis,
                style: tema.titleLarge!.copyWith(color: colorPrimario, fontWeight: FontWeight.w700),
              ),
            ),
          ],
        ),
        const SizedBox(height: 4),
        Text('Quién está fuera y cuándo', style: tema.bodySmall!.copyWith(color: colorNeutroOscuro)),
      ],
    );
    return LayoutBuilder(
      builder: (context, restricciones) => restricciones.maxWidth < 900
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                titulo,
                const SizedBox(height: 16),
                Leyenda(conDiaLleno: conDiaLleno),
              ],
            )
          : Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: titulo),
                const SizedBox(width: 16),
                Flexible(child: Leyenda(conDiaLleno: conDiaLleno)),
              ],
            ),
    );
  }
}

/// Anterior, Hoy, Siguiente, el título del rango, el selector Mes | Semana y, si corresponde, el filtro.
class _Barra extends StatelessWidget {
  final String titulo;
  final bool semana;
  final VoidCallback alAnterior;
  final VoidCallback alSiguiente;
  final VoidCallback alHoy;
  final void Function(bool semana) alCambiarModo;
  final Widget? filtro;

  const _Barra({
    required this.titulo,
    required this.semana,
    required this.alAnterior,
    required this.alSiguiente,
    required this.alHoy,
    required this.alCambiarModo,
    required this.filtro,
  });

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 8,
      runSpacing: 12,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        OutlinedButton(onPressed: alAnterior, child: const Text('Anterior')),
        OutlinedButton(onPressed: alHoy, child: const Text('Hoy')),
        OutlinedButton(onPressed: alSiguiente, child: const Text('Siguiente')),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Text(titulo, style: Theme.of(context).textTheme.titleMedium!.copyWith(fontWeight: FontWeight.w700)),
        ),
        SegmentedButton<bool>(
          showSelectedIcon: false,
          style: SegmentedButton.styleFrom(shape: const RoundedRectangleBorder()),
          segments: const [
            ButtonSegment(value: false, label: Text('Mes')),
            ButtonSegment(value: true, label: Text('Semana')),
          ],
          selected: {semana},
          onSelectionChanged: (elegido) => alCambiarModo(elegido.first),
        ),
        ?filtro,
      ],
    );
  }
}

/// Desplegable "Departamento" para RRHH y Gerencia; la primera opción es toda la empresa.
class _FiltroDepartamento extends ConsumerWidget {
  final int? elegido;
  final void Function(int?) alCambiar;

  const _FiltroDepartamento({required this.elegido, required this.alCambiar});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Si la lista aún no llega o falla, queda solo "Toda la empresa": el calendario sigue usable.
    final departamentos = ref.watch(listaDepartamentosProvider).value ?? const [];
    return SizedBox(
      width: 260,
      child: DropdownButtonFormField<int?>(
        initialValue: elegido,
        isExpanded: true,
        decoration: const InputDecoration(labelText: 'Departamento', isDense: true),
        items: [
          const DropdownMenuItem<int?>(value: null, child: Text('Toda la empresa')),
          for (final departamento in departamentos)
            DropdownMenuItem<int?>(
              value: departamento.id,
              child: Text(departamento.nombre, overflow: TextOverflow.ellipsis),
            ),
        ],
        onChanged: alCambiar,
      ),
    );
  }
}

/// Lo que hay bajo la barra: espera, error (con Reintentar) o la vista con los datos del rango pedido.
class _Cuerpo extends ConsumerWidget {
  final ClaveCalendario clave;
  final Widget Function(CalendarioEquipo calendario) construir;

  const _Cuerpo({required this.clave, required this.construir});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Cada rango tiene su propio provider: mientras carga uno nuevo no existe nada del anterior que pintar.
    return ref
        .watch(calendarioDelEquipoProvider(clave))
        .when(
          // Al reintentar se ve la espera en vez de seguir mostrando el error anterior.
          skipLoadingOnRefresh: false,
          loading: () => const SizedBox(height: 240, child: Center(child: CircularProgressIndicator())),
          error: (error, _) =>
              _Error(error: error, alReintentar: () => ref.invalidate(calendarioDelEquipoProvider(clave))),
          data: construir,
        );
  }
}

/// Mensaje de error. Si la API explica el problema con un 4xx (p. ej. sin departamento) se muestra su texto.
class _Error extends StatelessWidget {
  final Object error;
  final VoidCallback alReintentar;

  const _Error({required this.error, required this.alReintentar});

  @override
  Widget build(BuildContext context) {
    final apiExplica = error is ErrorApi && (error as ErrorApi).estado < 500;
    final sinDepartamento = error is ErrorApi && (error as ErrorApi).codigo == 'sin_departamento';
    return SizedBox(
      height: 240,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              apiExplica ? (error as ErrorApi).mensaje : 'No se pudo cargar el calendario.',
              textAlign: TextAlign.center,
            ),
            if (!sinDepartamento) ...[
              const SizedBox(height: 12),
              TextButton(onPressed: alReintentar, child: const Text('Reintentar')),
            ],
          ],
        ),
      ),
    );
  }
}
