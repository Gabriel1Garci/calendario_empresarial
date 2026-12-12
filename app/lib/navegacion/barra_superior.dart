// Widget de presentación: barra superior con la marca, el menú según el rol y la sesión.
// `MarcoPantalla` la une a un `Scaffold` para que cada pantalla la reutilice con una línea.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/cerrar_sesion.dart';
import '../auth/sesion.dart';
import '../empresa/nombre_empresa.dart';
import '../tema/logo_gestio.dart';
import '../usuarios/roles.dart';

/// Una opción del menú: texto y ruta a la que lleva.
class EntradaMenu {
  final String etiqueta;
  final String ruta;

  const EntradaMenu(this.etiqueta, this.ruta);
}

/// Un menú desplegable de la barra ancha: un título y las entradas que agrupa.
class GrupoMenu {
  final String etiqueta;
  final List<EntradaMenu> entradas;

  const GrupoMenu(this.etiqueta, this.entradas);
}

/// Nombre del menú desplegable que agrupa la configuración de la organización.
const etiquetaMenuOrganizacion = 'Organización';

/// Pantallas de configuración que se agrupan bajo "Organización" en la barra ancha.
const entradasDeOrganizacion = [
  EntradaMenu('Departamentos', '/departamentos'),
  EntradaMenu('Feriados', '/feriados'),
  EntradaMenu('Catálogos', '/catalogos'),
  EntradaMenu('Empleados', '/empleados'),
];

/// Nombre del menú desplegable de lo que la persona registra (ausencias, tardanzas y horas extra).
const etiquetaMenuRegistros = 'Registros';

const _entradaIncidencias = EntradaMenu('Ausencias y tardanzas', '/incidencias');
const _entradaHorasExtra = EntradaMenu('Horas extra', '/horas-extra');

/// Pantallas que se agrupan bajo "Registros". Un grupo de una sola entrada sigue siendo desplegable.
const entradasDeRegistros = [_entradaIncidencias, _entradaHorasExtra];

/// Nombre del menú desplegable de la planilla y de los recibos propios.
const etiquetaMenuPlanilla = 'Planilla';

const _entradaPlanillaQuincenal = EntradaMenu('Planilla quincenal', '/planilla');
const _entradaMisRecibos = EntradaMenu('Mis recibos', '/recibos');

/// Pantallas que se agrupan bajo "Planilla".
const entradasDePlanilla = [_entradaPlanillaQuincenal, _entradaMisRecibos];

/// Nombre del menú desplegable de los reportes de dirección (panel de Gerencia y, después, la auditoría).
const etiquetaMenuReportes = 'Reportes';

const _entradaPanelGerencia = EntradaMenu('Panel de Gerencia', '/gerencia');
const _entradaAuditoria = EntradaMenu('Auditoría', '/auditoria');

/// Pantallas que se agrupan bajo "Reportes". Agregar una pantalla de reportes es una línea más aquí y en `entradasMenu`.
const entradasDeReportes = [_entradaPanelGerencia, _entradaAuditoria];

/// Los desplegables de la barra ancha, en el orden en que aparecen.
const gruposDeMenu = [
  GrupoMenu(etiquetaMenuOrganizacion, entradasDeOrganizacion),
  GrupoMenu(etiquetaMenuRegistros, entradasDeRegistros),
  GrupoMenu(etiquetaMenuPlanilla, entradasDePlanilla),
  GrupoMenu(etiquetaMenuReportes, entradasDeReportes),
];

/// Opciones planas que ve cada rol (el menú angosto las lista todas). Las rebanadas siguientes agregan aquí sus entradas.
List<EntradaMenu> entradasMenu(String rol) => [
  const EntradaMenu('Inicio', '/'),
  if (rolesConCalendario.contains(rol)) const EntradaMenu('Calendario', '/calendario'),
  if (rolesConAccesoAUsuarios.contains(rol)) const EntradaMenu('Usuarios', '/usuarios'),
  if (rolesConAccesoAOrganizacion.contains(rol)) ...entradasDeOrganizacion,
  if (rolesQueSolicitan.contains(rol)) const EntradaMenu('Mis solicitudes', '/solicitudes'),
  if (rolesQueSolicitan.contains(rol)) _entradaIncidencias,
  if (rolesQueRegistranHorasExtra.contains(rol)) _entradaHorasExtra,
  if (rolesQueAprueban.contains(rol)) const EntradaMenu('Aprobaciones', '/aprobaciones'),
  if (rolesConPlanilla.contains(rol)) _entradaPlanillaQuincenal,
  if (rolesQueSolicitan.contains(rol)) _entradaMisRecibos,
  if (rolesConPanelGerencia.contains(rol)) _entradaPanelGerencia,
  if (rolesConAuditoria.contains(rol)) _entradaAuditoria,
];

/// Lo que se ve en la barra ancha: botones directos y, en lugar de las pantallas agrupadas, un desplegable por grupo
/// (en el lugar de su primera entrada, con solo las entradas que el rol tiene).
List<Widget> _botonesDeLaBarra(BuildContext context, String rol) {
  final plano = entradasMenu(rol);
  final botones = <Widget>[];
  final gruposAgregados = <GrupoMenu>{};
  for (final entrada in plano) {
    final grupo = gruposDeMenu.where((g) => g.entradas.contains(entrada)).firstOrNull;
    if (grupo == null) {
      botones.add(TextButton(onPressed: () => context.go(entrada.ruta), child: Text(entrada.etiqueta)));
    } else if (gruposAgregados.add(grupo)) {
      botones.add(
        DesplegableMenu(
          titulo: grupo.etiqueta,
          entradas: [
            for (final e in grupo.entradas)
              if (plano.contains(e)) e,
          ],
        ),
      );
    }
  }
  return botones;
}

/// Botón con título que despliega sus entradas (Organización, Registros...).
class DesplegableMenu extends StatelessWidget {
  final String titulo;
  final List<EntradaMenu> entradas;

  const DesplegableMenu({super.key, required this.titulo, required this.entradas});

  @override
  Widget build(BuildContext context) {
    final estiloBoton = Theme.of(context).textTheme.labelLarge?.copyWith(color: Theme.of(context).colorScheme.primary);
    return PopupMenuButton<String>(
      // Sin tooltip: el texto del botón ya es su nombre accesible (con tooltip se leería "Organización Organización").
      tooltip: '',
      onSelected: context.go,
      itemBuilder: (_) => [
        for (final entrada in entradas) PopupMenuItem(value: entrada.ruta, child: Text(entrada.etiqueta)),
      ],
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(titulo, style: estiloBoton),
            const Icon(Icons.arrow_drop_down, size: 20),
          ],
        ),
      ),
    );
  }
}

/// Por debajo de este ancho el menú pasa a un botón desplegable y se oculta el nombre.
const _anchoMinimoCompleto = 960.0;

/// Ancho máximo del nombre de la empresa en la barra ancha (unos 35 caracteres); más largo se corta con "…".
const _anchoMaximoNombreEmpresa = 280.0;

class BarraSuperior extends ConsumerWidget implements PreferredSizeWidget {
  const BarraSuperior({super.key});

  @override
  Size get preferredSize => const Size.fromHeight(kToolbarHeight);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuario = ref.watch(sesionProvider).value;
    final entradas = entradasMenu(usuario?.rol ?? '');
    final angosto = MediaQuery.sizeOf(context).width < _anchoMinimoCompleto;
    final nombreEmpresa = ref.watch(nombreEmpresaProvider).value ?? nombreEmpresaDeRespaldo;
    void cerrarSesion() => cerrarSesionAvisandoErrores(context, ref);

    return AppBar(
      title: Row(
        children: [
          const LogoGestio(altura: 36),
          if (!angosto) ...[
            const SizedBox(width: 8),
            // Un nombre largo se corta con "…"; el tope deja siempre sitio al menú desplazable.
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: _anchoMaximoNombreEmpresa),
              child: Text(nombreEmpresa, maxLines: 1, overflow: TextOverflow.ellipsis),
            ),
            const SizedBox(width: 24),
            // Con muchas entradas (RRHH) el menú se desplaza en horizontal en vez de desbordar la barra.
            Flexible(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(children: _botonesDeLaBarra(context, usuario?.rol ?? '')),
              ),
            ),
          ],
        ],
      ),
      actions: [
        if (angosto)
          PopupMenuButton<String>(
            icon: const Icon(Icons.menu),
            tooltip: 'Menú',
            onSelected: context.go,
            itemBuilder: (_) => [
              for (final entrada in entradas) PopupMenuItem(value: entrada.ruta, child: Text(entrada.etiqueta)),
            ],
          )
        else if (usuario != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            child: Center(child: Text(usuario.nombre)),
          ),
        if (angosto)
          IconButton(icon: const Icon(Icons.logout), tooltip: 'Cerrar sesión', onPressed: cerrarSesion)
        else
          TextButton(onPressed: cerrarSesion, child: const Text('Cerrar sesión')),
        const SizedBox(width: 8),
      ],
    );
  }
}

/// Scaffold común de las pantallas internas: barra superior + contenido.
class MarcoPantalla extends StatelessWidget {
  final Widget cuerpo;

  const MarcoPantalla({super.key, required this.cuerpo});

  @override
  Widget build(BuildContext context) => Scaffold(appBar: const BarraSuperior(), body: cuerpo);
}
