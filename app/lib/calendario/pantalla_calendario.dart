// Widget de presentación con estado local (la vista, la fecha, el departamento y el día elegido): pantalla Calendario.
// Pide los datos del rango visible a `calendarioDelEquipoProvider` y los pinta con `VistaMes` o `VistaSemana`,
// dentro de `CalendarioConDetalle`: en pantalla ancha el detalle del día va al lado; si no cabe, abre un diálogo.
// Al cambiar de rango el título cambia de inmediato y, mientras llega la respuesta, solo se ve la espera.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../departamentos/lista_departamentos.dart';
import '../navegacion/barra_superior.dart';
import '../usuarios/roles.dart';
import 'calendario_del_equipo.dart';
import 'calendario_con_detalle.dart';
import 'cuerpo_calendario.dart';
import 'encabezado_calendario.dart';
import 'fechas_calendario.dart';
import 'vista_mes.dart';
import 'vista_semana.dart';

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

  /// Último día que se tocó en la cuadrícula (al abrir, hoy): lo muestra el panel y decide qué semana se abre
  /// al pasar de Mes a Semana.
  late DateTime? _elegido = _hoy;

  /// `null` es toda la empresa (solo RRHH y Gerencia pueden elegir otro).
  int? _departamentoId;

  @override
  void initState() {
    super.initState();
    refrescarSiYaEstabaEnMemoria(ref, _clave, sigueMontada: () => mounted);
  }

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
    _elegido = _hoy;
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

  void _elegirDia(DateTime dia) => setState(() => _elegido = dia);

  /// El día elegido solo vale si está entre los días que se ven; si no, el panel invita a elegir uno.
  DateTime? get _elegidoVisible {
    final dias = _modo == _Modo.mes ? diasDelMes(_fecha) : diasDeLaSemana(_fecha);
    return dias.contains(_elegido) ? _elegido : null;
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
        child: Card(
          margin: EdgeInsets.zero,
          child: Padding(
            padding: EdgeInsets.all(angosto ? 24 : 32),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                EncabezadoCalendario(
                  titulo: 'Calendario',
                  textoAuxiliar: 'Quién está fuera y cuándo',
                  conDiaLleno: _departamentoId != null || !veTodaLaEmpresa,
                ),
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
                CuerpoCalendario(
                  clave: clave,
                  construir: (calendario) => CalendarioConDetalle(
                    calendario: calendario,
                    diaElegido: _elegidoVisible,
                    alElegirDia: _elegirDia,
                    altoMaximoPanel: _modo == _Modo.mes ? altoMaximoPanelMes : altoMaximoPanelSemana,
                    cuadricula: (alElegirDia, diaMarcado) => _modo == _Modo.mes
                        ? VistaMes(
                            mes: _fecha,
                            calendario: calendario,
                            hoy: _hoy,
                            alElegirDia: alElegirDia,
                            diaElegido: diaMarcado,
                          )
                        : VistaSemana(
                            dia: _fecha,
                            calendario: calendario,
                            hoy: _hoy,
                            alElegirDia: alElegirDia,
                            diaElegido: diaMarcado,
                          ),
                  ),
                ),
              ],
            ),
          ),
        ),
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
    // Semantics aparte (ver Known Issues): un campo dentro de una Card se fusiona con ella en accesibilidad.
    return Semantics(
      container: true,
      child: SizedBox(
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
      ),
    );
  }
}
