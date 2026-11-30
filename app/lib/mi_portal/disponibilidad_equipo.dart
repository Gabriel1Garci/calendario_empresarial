// Widget de presentación con estado local (el mes visible): tarjeta "Disponibilidad de equipo" de Mi portal.
// Reutiliza `VistaMes`, `EncabezadoCalendario` y `CuerpoCalendario` de la pantalla Calendario; solo aporta
// la navegación entre meses y el enlace al calendario completo. Si falla, solo la tarjeta muestra el error.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../calendario/calendario_api.dart';
import '../calendario/calendario_del_equipo.dart';
import '../calendario/cuerpo_calendario.dart';
import '../calendario/dialogo_dia.dart';
import '../calendario/encabezado_calendario.dart';
import '../calendario/fechas_calendario.dart';
import '../calendario/vista_mes.dart';
import '../usuarios/roles.dart';

/// Por debajo de este ancho el relleno de la tarjeta baja de 32 a 24 (igual que en la pantalla Calendario).
const _anchoMovil = 700.0;

class DisponibilidadEquipo extends ConsumerStatefulWidget {
  /// Solo para pruebas: fija qué día es "hoy". Sin él se usa la fecha del equipo.
  final DateTime? hoy;

  const DisponibilidadEquipo({super.key, this.hoy});

  @override
  ConsumerState<DisponibilidadEquipo> createState() => _EstadoDisponibilidadEquipo();
}

class _EstadoDisponibilidadEquipo extends ConsumerState<DisponibilidadEquipo> {
  late final DateTime _hoy = soloFecha(widget.hoy ?? DateTime.now());

  /// Primer día del mes visible.
  late DateTime _mes = DateTime(_hoy.year, _hoy.month, 1);

  @override
  void initState() {
    super.initState();
    final dias = diasDelMes(_mes);
    refrescarSiYaEstabaEnMemoria(ref, claveDeCalendario(dias.first, dias.last), sigueMontada: () => mounted);
  }

  void _anterior() => setState(() => _mes = mesAnterior(_mes));

  void _siguiente() => setState(() => _mes = mesSiguiente(_mes));

  Future<void> _abrirDia(DateTime dia, CalendarioEquipo calendario) {
    return showDialog<void>(
      context: context,
      builder: (_) => DialogoDia(dia: dia, calendario: calendario),
    );
  }

  @override
  Widget build(BuildContext context) {
    final rol = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol));
    final angosto = MediaQuery.sizeOf(context).width < _anchoMovil;
    final dias = diasDelMes(_mes);
    // Sin departamento en la clave: la API usa el de la persona; RRHH ve toda la empresa.
    final clave = claveDeCalendario(dias.first, dias.last);
    return Card(
      margin: EdgeInsets.zero,
      child: Container(
        width: double.infinity,
        padding: EdgeInsets.all(angosto ? 24 : 32),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            EncabezadoCalendario(
              titulo: 'Disponibilidad de equipo — ${tituloDeMes(_mes)}',
              textoAuxiliar: rolesQueVenTodaLaEmpresa.contains(rol)
                  ? 'Quién está fuera en toda la empresa'
                  : 'Quién está fuera en tu departamento',
              conDiaLleno: !rolesQueVenTodaLaEmpresa.contains(rol),
            ),
            const SizedBox(height: 16),
            _Navegacion(alAnterior: _anterior, alSiguiente: _siguiente),
            const SizedBox(height: 16),
            CuerpoCalendario(
              clave: clave,
              construir: (calendario) => VistaMes(
                mes: _mes,
                calendario: calendario,
                hoy: _hoy,
                alElegirDia: (dia) => _abrirDia(dia, calendario),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Botones de mes anterior y siguiente, y el enlace al calendario completo.
class _Navegacion extends StatelessWidget {
  final VoidCallback alAnterior;
  final VoidCallback alSiguiente;

  const _Navegacion({required this.alAnterior, required this.alSiguiente});

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        IconButton.outlined(
          tooltip: 'Mes anterior',
          style: IconButton.styleFrom(shape: const RoundedRectangleBorder()),
          onPressed: alAnterior,
          icon: const Icon(Icons.chevron_left),
        ),
        IconButton.outlined(
          tooltip: 'Mes siguiente',
          style: IconButton.styleFrom(shape: const RoundedRectangleBorder()),
          onPressed: alSiguiente,
          icon: const Icon(Icons.chevron_right),
        ),
        // `go`, como los demás enlaces del portal.
        TextButton(onPressed: () => context.go('/calendario'), child: const Text('Ver calendario completo')),
      ],
    );
  }
}
