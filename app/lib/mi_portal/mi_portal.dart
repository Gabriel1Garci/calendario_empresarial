// Widget de presentación: "Mi portal", la parte de Inicio para quien solicita días. Muestra el saldo de vacaciones,
// los accesos rápidos, la disponibilidad del equipo, las últimas solicitudes y los ajustes de RRHH.
// Desde [anchoDosColumnas] va en dos columnas: a la izquierda el saldo (tarjetas una por fila), los accesos y los
// ajustes; a la derecha la disponibilidad del equipo y, debajo, las últimas solicitudes. Más angosto, todo apilado.
// Pide los datos solo cuando se muestra.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../saldo/lista_ajustes.dart';
import '../saldo/mi_saldo.dart';
import '../saldo/saldo_api.dart';
import '../tema/tema.dart';
import '../calendario/calendario_con_detalle.dart' show anchoMinimoCuadricula;
import '../usuarios/roles.dart';
import 'disponibilidad_equipo.dart';
import 'tarjeta_con_titulo.dart';
import 'tarjetas_saldo.dart';
import 'ultimas_solicitudes.dart';

const _notaSinFechaDeIngreso = 'Recursos Humanos aún no registra tu fecha de ingreso: todavía no acumulas días.';

/// Ancho fijo de la columna izquierda (saldo, accesos y ajustes) cuando hay dos columnas.
const double anchoColumnaSaldo = 300;

const double _separacionEntreColumnas = 24;

/// Desde este ancho Mi portal se reparte en dos columnas. Se deriva para que la columna derecha siempre dé a la
/// cuadrícula del calendario su mínimo (`anchoMinimoCuadricula`) descontando el relleno de la tarjeta a cada lado;
/// con menos, la cuadrícula se desplazaría en horizontal.
const double anchoDosColumnas =
    anchoColumnaSaldo + _separacionEntreColumnas + 2 * rellenoTarjetaDisponibilidad + anchoMinimoCuadricula;

class MiPortal extends ConsumerWidget {
  /// Rol de la sesión: decide si se muestra el acceso a Aprobaciones.
  final String rol;

  const MiPortal({super.key, required this.rol});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return LayoutBuilder(
      builder: (context, restricciones) {
        final dosColumnas = restricciones.maxWidth >= anchoDosColumnas;
        final columnaSaldo = _ColumnaSaldo(rol: rol, enColumna: dosColumnas);
        if (!dosColumnas) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              columnaSaldo,
              const SizedBox(height: 24),
              const DisponibilidadEquipo(),
              const SizedBox(height: 24),
              const UltimasSolicitudes(),
            ],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(width: anchoColumnaSaldo, child: columnaSaldo),
            const SizedBox(width: _separacionEntreColumnas),
            const Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [DisponibilidadEquipo(), SizedBox(height: 24), UltimasSolicitudes()],
              ),
            ),
          ],
        );
      },
    );
  }
}

/// Título "Mi portal" y el saldo con sus accesos y ajustes; con `enColumna` las tarjetas van una por fila.
class _ColumnaSaldo extends ConsumerWidget {
  final String rol;
  final bool enColumna;

  const _ColumnaSaldo({required this.rol, required this.enColumna});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final saldo = ref.watch(miSaldoProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Mi portal', style: Theme.of(context).textTheme.titleLarge),
        const SizedBox(height: 12),
        saldo.when(
          loading: () => const Center(
            child: Padding(padding: EdgeInsets.all(24), child: CircularProgressIndicator()),
          ),
          error: (_, _) => Row(
            children: [
              const Flexible(child: Text('No se pudo cargar tu saldo.')),
              TextButton(
                onPressed: () => ref.read(miSaldoProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
          data: (detalle) => _ContenidoSaldo(detalle: detalle, rol: rol, enColumna: enColumna),
        ),
      ],
    );
  }
}

class _ContenidoSaldo extends StatelessWidget {
  final DetalleSaldo detalle;
  final String rol;
  final bool enColumna;

  const _ContenidoSaldo({required this.detalle, required this.rol, required this.enColumna});

  /// Nota bajo las tarjetas: falta la fecha de ingreso, o cuánto suman los ajustes de RRHH.
  String? get _nota {
    if (detalle.fechaIngreso == null) return _notaSinFechaDeIngreso;
    if (detalle.saldo.hayAjustes) return 'Incluye ajustes de RRHH: ${diasConSigno(detalle.saldo.ajustes)} días.';
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final nota = _nota;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TarjetasSaldo(saldo: detalle.saldo, acumula: detalle.fechaIngreso != null, enColumna: enColumna),
        if (nota != null) Padding(padding: const EdgeInsets.only(top: 12), child: Text(nota)),
        const SizedBox(height: 16),
        Wrap(
          spacing: 12,
          runSpacing: 8,
          children: [
            OutlinedButton(
              style: OutlinedButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: () => context.go('/solicitudes'),
              child: const Text('Mis solicitudes'),
            ),
            if (rolesQueAprueban.contains(rol))
              OutlinedButton(
                style: OutlinedButton.styleFrom(minimumSize: tamanoBotonDialogo),
                onPressed: () => context.go('/aprobaciones'),
                child: const Text('Aprobaciones'),
              ),
          ],
        ),
        if (detalle.ajustes.isNotEmpty) ...[const SizedBox(height: 24), _Ajustes(ajustes: detalle.ajustes)],
      ],
    );
  }
}

/// Historial de ajustes de RRHH (el más reciente primero, como lo envía la API).
class _Ajustes extends StatelessWidget {
  final List<AjusteSaldo> ajustes;

  const _Ajustes({required this.ajustes});

  @override
  Widget build(BuildContext context) {
    return TarjetaConTitulo(
      titulo: 'Ajustes de saldo',
      hijo: ListaAjustes(ajustes: ajustes),
    );
  }
}
