// Widgets de presentación: las cinco secciones del Panel de Gerencia (Fuera hoy, Ranking, Horas extra, Saldos y
// Solicitudes con más de 2 días). Cada una es una tarjeta con título y, si no hay datos, su texto de vacío.

import 'package:material_ui/material_ui.dart';

import '../planilla/planilla_api.dart' show PersonaResumen, dinero;
import '../tema/tabla_desplazable.dart';
import 'panel_gerencia.dart';

const _sinDepartamento = 'Sin departamento';

const _tiposDeSolicitud = {
  'vacaciones': 'Vacaciones',
  'permiso_dia': 'Permiso de día',
  'permiso_horas': 'Permiso por horas',
};

const _estadosPendientes = {'pendiente_supervisor': 'Pendiente supervisor', 'pendiente_rrhh': 'Pendiente RRHH'};

String _dosCifras(int n) => n.toString().padLeft(2, '0');

/// "05/12/2026 09:22": la hora UTC que envía la API, en hora de Panamá (UTC-5, sin horario de verano).
String fechaHoraPanama(DateTime utc) {
  final panama = utc.toUtc().subtract(const Duration(hours: 5));
  return '${_dosCifras(panama.day)}/${_dosCifras(panama.month)}/${panama.year} ${_dosCifras(panama.hour)}:${_dosCifras(panama.minute)}';
}

/// Tarjeta con título y contenido, base de cada sección.
class _SeccionTarjeta extends StatelessWidget {
  final String titulo;
  final Widget hijo;

  const _SeccionTarjeta({required this.titulo, required this.hijo});

  @override
  Widget build(BuildContext context) => Card(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(titulo, style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 12),
          hijo,
        ],
      ),
    ),
  );
}

/// Sección "Fuera hoy" y las demás: la tabla va sin tarjeta propia dentro de la sección.
class _TablaDeSeccion extends StatelessWidget {
  final List<String> columnas;
  final List<List<String>> filas;

  const _TablaDeSeccion({required this.columnas, required this.filas});

  @override
  Widget build(BuildContext context) => TablaDesplazable(
    columnas: [for (final c in columnas) DataColumn(label: Text(c))],
    filas: [
      for (final fila in filas) DataRow(cells: [for (final celda in fila) DataCell(Text(celda))]),
    ],
  );
}

String _nombres(List<PersonaResumen> personas) =>
    personas.isEmpty ? '—' : personas.map((p) => p.nombreCompleto).join(', ');

/// Quién está fuera hoy: una fila por departamento con Vacaciones, Permisos y Ausencias.
class SeccionFueraHoy extends StatelessWidget {
  final List<FueraHoyDepartamento> departamentos;

  const SeccionFueraHoy({super.key, required this.departamentos});

  @override
  Widget build(BuildContext context) => _SeccionTarjeta(
    titulo: 'Fuera hoy',
    hijo: departamentos.isEmpty
        ? const Text('Nadie está fuera hoy.')
        : Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final d in departamentos)
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(d.departamento.nombre, style: Theme.of(context).textTheme.titleSmall),
                      _lineaDeMotivo(context, 'Vacaciones', d.vacaciones),
                      _lineaDeMotivo(context, 'Permisos', d.permisos),
                      _lineaDeMotivo(context, 'Ausencias', d.ausencias),
                    ],
                  ),
                ),
            ],
          ),
  );

  Widget _lineaDeMotivo(BuildContext context, String motivo, List<PersonaResumen> personas) => Padding(
    padding: const EdgeInsets.only(top: 4),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(width: 110, child: Text(motivo, style: Theme.of(context).textTheme.labelLarge)),
        Expanded(child: Text(_nombres(personas))),
      ],
    ),
  );
}

/// Ranking por persona del período.
class SeccionRanking extends StatelessWidget {
  final List<FilaRanking> filas;

  const SeccionRanking({super.key, required this.filas});

  @override
  Widget build(BuildContext context) => _SeccionTarjeta(
    titulo: 'Ranking por persona',
    hijo: filas.isEmpty
        ? const Text('Sin registros en el período.')
        : _TablaDeSeccion(
            columnas: const [
              'Persona',
              'Departamento',
              'Ausencias justificadas',
              'Ausencias injustificadas',
              'Tardanzas',
              'Minutos de tardanza',
              'Días de permiso',
              'Horas de permiso',
            ],
            filas: [
              for (final f in filas)
                [
                  f.persona.nombreCompleto,
                  f.departamento?.nombre ?? '—',
                  '${f.ausenciasJustificadas}',
                  '${f.ausenciasInjustificadas}',
                  '${f.tardanzas}',
                  '${f.minutosTardanza}',
                  f.diasPermiso,
                  f.horasPermiso,
                ],
            ],
          ),
  );
}

/// Horas extra pagadas por departamento en el período.
class SeccionHorasExtra extends StatelessWidget {
  final List<HorasExtraDepartamento> filas;

  const SeccionHorasExtra({super.key, required this.filas});

  @override
  Widget build(BuildContext context) => _SeccionTarjeta(
    titulo: 'Horas extra por departamento',
    hijo: filas.isEmpty
        ? const Text('Sin horas extra pagadas en el período.')
        : _TablaDeSeccion(
            columnas: const ['Departamento', 'Horas', 'Monto pagado'],
            filas: [
              for (final f in filas)
                [f.departamento.isEmpty ? _sinDepartamento : f.departamento, f.horas, dinero(f.montoPagado)],
            ],
          ),
  );
}

/// Saldos de vacaciones: dos listas, las de más de 30 días y las negativas.
class SeccionSaldos extends StatelessWidget {
  final List<SaldoPersona> masDe30;
  final List<SaldoPersona> negativos;

  const SeccionSaldos({super.key, required this.masDe30, required this.negativos});

  @override
  Widget build(BuildContext context) => _SeccionTarjeta(
    titulo: 'Saldos de vacaciones',
    hijo: LayoutBuilder(
      builder: (context, restricciones) {
        final listaMasDe30 = _ListaDeSaldos(
          titulo: 'Más de 30 días',
          vacio: 'Nadie tiene más de 30 días.',
          saldos: masDe30,
        );
        final listaNegativos = _ListaDeSaldos(
          titulo: 'Saldo negativo',
          vacio: 'Nadie tiene saldo negativo.',
          saldos: negativos,
        );
        if (restricciones.maxWidth < 640) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [listaMasDe30, const SizedBox(height: 16), listaNegativos],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(child: listaMasDe30),
            const SizedBox(width: 24),
            Expanded(child: listaNegativos),
          ],
        );
      },
    ),
  );
}

class _ListaDeSaldos extends StatelessWidget {
  final String titulo;
  final String vacio;
  final List<SaldoPersona> saldos;

  const _ListaDeSaldos({required this.titulo, required this.vacio, required this.saldos});

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(titulo, style: Theme.of(context).textTheme.titleSmall),
      const SizedBox(height: 8),
      if (saldos.isEmpty)
        Text(vacio)
      else
        for (final s in saldos)
          Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: Text('${s.persona.nombreCompleto} · ${s.departamento?.nombre ?? '—'}')),
                const SizedBox(width: 12),
                Text(s.disponibles, style: Theme.of(context).textTheme.labelLarge),
              ],
            ),
          ),
    ],
  );
}

/// Solicitudes que llevan más de 2 días esperando.
class SeccionSolicitudesAntiguas extends StatelessWidget {
  final List<SolicitudAntigua> solicitudes;

  const SeccionSolicitudesAntiguas({super.key, required this.solicitudes});

  @override
  Widget build(BuildContext context) => _SeccionTarjeta(
    titulo: 'Solicitudes con más de 2 días',
    hijo: solicitudes.isEmpty
        ? const Text('No hay solicitudes con más de 2 días.')
        : _TablaDeSeccion(
            columnas: const ['Persona', 'Departamento', 'Tipo', 'Estado', 'Enviada', 'Días esperando'],
            filas: [
              for (final s in solicitudes)
                [
                  s.persona.nombreCompleto,
                  s.departamento?.nombre ?? '—',
                  _tiposDeSolicitud[s.tipo] ?? s.tipo,
                  _estadosPendientes[s.estado] ?? s.estado,
                  fechaHoraPanama(s.enviadaEn),
                  '${s.diasEsperando}',
                ],
            ],
          ),
  );
}
