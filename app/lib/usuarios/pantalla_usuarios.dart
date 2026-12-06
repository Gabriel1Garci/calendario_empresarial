// Widget de presentación: tabla de usuarios con sus acciones. El administrador gestiona a todos; RRHH a todos
// menos al Admin (que no ve) y a sí mismo. Qué botones salen en cada fila lo deciden las funciones de roles.dart.
// Tras cada acción pide la lista de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../departamentos/departamentos_api.dart';
import '../departamentos/lista_departamentos.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'dialogo_contrasena_temporal.dart';
import 'formulario_usuario.dart';
import 'lista_usuarios.dart';
import 'roles.dart';
import 'usuarios_api.dart';

class PantallaUsuarios extends ConsumerWidget {
  const PantallaUsuarios({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuarios = ref.watch(listaUsuariosProvider);
    return MarcoPantalla(
      cuerpo: usuarios.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('No se pudo cargar la lista de usuarios.'),
              const SizedBox(height: 12),
              TextButton(
                onPressed: () => ref.read(listaUsuariosProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
        ),
        data: (pagina) => _Contenido(pagina: pagina),
      ),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final PaginaUsuarios pagina;

  const _Contenido({required this.pagina});

  Future<void> _abrirFormulario(BuildContext context, WidgetRef ref, [UsuarioAdmin? usuario]) async {
    final guardo = await showDialog<bool>(
      context: context,
      builder: (_) => FormularioUsuario(usuario: usuario),
    );
    if (guardo != true) return;
    // Si el admin se editó a sí mismo (por ejemplo su rol), el menú debe reflejarlo: se vuelve a pedir /auth/yo.
    if (usuario != null && usuario.id == ref.read(sesionProvider).value?.id) ref.invalidate(sesionProvider);
    await ref.read(listaUsuariosProvider.notifier).recargar();
  }

  Future<void> _abrirContrasenaTemporal(BuildContext context, WidgetRef ref, UsuarioAdmin usuario) async {
    final mensajero = ScaffoldMessenger.of(context);
    final asignada = await showDialog<bool>(
      context: context,
      builder: (_) => DialogoContrasenaTemporal(usuario: usuario),
    );
    if (asignada != true) return;
    mensajero.showSnackBar(const SnackBar(content: Text('Contraseña temporal asignada. Deberá cambiarla al entrar.')));
    await ref.read(listaUsuariosProvider.notifier).recargar();
  }

  /// Ejecuta una acción de la API; si falla muestra el mensaje en un SnackBar. Siempre recarga la lista.
  Future<void> _ejecutar(BuildContext context, WidgetRef ref, Future<void> Function() accion) async {
    final mensajero = ScaffoldMessenger.of(context);
    try {
      await accion();
    } on ErrorApi catch (error) {
      mensajero.showSnackBar(SnackBar(content: Text(error.mensaje)));
    } catch (_) {
      mensajero.showSnackBar(const SnackBar(content: Text(mensajeSinConexion)));
    }
    await ref.read(listaUsuariosProvider.notifier).recargar();
  }

  Future<void> _confirmarDesactivar(BuildContext context, WidgetRef ref, UsuarioAdmin usuario) async {
    final confirmado = await showDialog<bool>(
      context: context,
      builder: (contexto) => AlertDialog(
        title: const Text('Desactivar usuario'),
        content: Text('¿Desactivar a ${usuario.nombreCompleto}? No podrá iniciar sesión.'),
        actions: [
          TextButton(onPressed: () => Navigator.of(contexto).pop(false), child: const Text('Cancelar')),
          FilledButton(
            style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
            onPressed: () => Navigator.of(contexto).pop(true),
            child: const Text('Desactivar'),
          ),
        ],
      ),
    );
    if (confirmado != true || !context.mounted) return;
    await _ejecutar(context, ref, () => ref.read(usuariosApiProvider).desactivar(usuario.id));
  }

  String _estado(UsuarioAdmin usuario) => usuario.bloqueado ? 'Bloqueado' : (usuario.activo ? 'Activo' : 'Inactivo');

  DataRow _fila(
    BuildContext context,
    WidgetRef ref,
    UsuarioSesion sesion,
    UsuarioAdmin usuario,
    Map<int, String> nombresDeDepartamento,
  ) {
    final api = ref.read(usuariosApiProvider);
    final gestiona = puedeGestionarUsuario(
      sesion.rol,
      idActor: sesion.id,
      idObjetivo: usuario.id,
      rolObjetivo: usuario.rol,
    );
    return DataRow(
      cells: [
        DataCell(Text(usuario.nombreCompleto)),
        DataCell(Text(usuario.correo)),
        DataCell(Text(usuario.cedula)),
        DataCell(Text(nombresDeRol[usuario.rol] ?? usuario.rol)),
        DataCell(Text(nombresDeDepartamento[usuario.departamentoId] ?? '—')),
        DataCell(Text(_estado(usuario))),
        DataCell(
          Center(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (gestiona) ...[
                  OutlinedButton(
                    style: estiloBotonRecuadroEditar(),
                    onPressed: () => _abrirFormulario(context, ref, usuario),
                    child: const Text('Editar'),
                  ),
                  const SizedBox(width: 8),
                  if (usuario.activo)
                    OutlinedButton(
                      style: estiloBotonRecuadroPeligro(),
                      onPressed: () => _confirmarDesactivar(context, ref, usuario),
                      child: const Text('Desactivar'),
                    )
                  else
                    TextButton(
                      onPressed: () => _ejecutar(context, ref, () => api.activar(usuario.id)),
                      child: const Text('Activar'),
                    ),
                  if (usuario.bloqueado)
                    TextButton(
                      onPressed: () => _ejecutar(context, ref, () => api.desbloquear(usuario.id)),
                      child: const Text('Desbloquear'),
                    ),
                ],
                if (puedeAsignarContrasenaTemporal(sesion.rol, usuario.rol))
                  TextButton(
                    onPressed: () => _abrirContrasenaTemporal(context, ref, usuario),
                    child: const Text('Contraseña temporal'),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final sesion = ref.watch(sesionProvider).value;
    // El guardia de navegación garantiza sesión aquí; se protege igual por si hay un parpadeo al cerrarla.
    if (sesion == null) return const SizedBox.shrink();
    // Si la lista de departamentos aún no llega (o falló), la columna muestra "—" en vez de bloquear la tabla.
    final nombresDeDepartamento = {
      for (final departamento in ref.watch(listaDepartamentosProvider).value ?? <Departamento>[])
        departamento.id: departamento.nombre,
    };
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text('Usuarios', style: Theme.of(context).textTheme.headlineSmall),
              if (rolesQuePuedeDar(sesion.rol).isNotEmpty)
                FilledButton(
                  style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                  onPressed: () => _abrirFormulario(context, ref),
                  child: const Text('Nuevo usuario'),
                ),
            ],
          ),
          const SizedBox(height: 16),
          // La tarjeta se ajusta al ancho real de la tabla (hasta la columna de acciones)
          // para no dejar una línea larga y vacía en pantallas anchas.
          Card(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  DataTable(
                    columnSpacing: 16,
                    horizontalMargin: 12,
                    columns: const [
                      DataColumn(label: Text('Nombre')),
                      DataColumn(label: Text('Correo')),
                      DataColumn(label: Text('Cédula')),
                      DataColumn(label: Text('Rol')),
                      DataColumn(label: Text('Departamento')),
                      DataColumn(label: Text('Estado')),
                      DataColumn(headingRowAlignment: MainAxisAlignment.center, label: Text('Acciones')),
                    ],
                    rows: [
                      for (final usuario in pagina.usuarios)
                        _fila(context, ref, sesion, usuario, nombresDeDepartamento),
                    ],
                  ),
                  _BarraPaginacion(pagina: pagina),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Barra inferior de paginación: muestra el rango visible, selector de filas por página y Anterior / Siguiente.
class _BarraPaginacion extends ConsumerWidget {
  final PaginaUsuarios pagina;

  const _BarraPaginacion({required this.pagina});

  static const _opcionesPorPagina = [10, 20, 50];

  String _resumen() {
    if (pagina.total == 0) return 'Sin usuarios registrados';
    final desde = (pagina.pagina - 1) * pagina.porPagina + 1;
    final hasta = desde + pagina.usuarios.length - 1;
    return 'Mostrando $desde–$hasta de ${pagina.total}';
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final notifier = ref.read(listaUsuariosProvider.notifier);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(_resumen(), style: Theme.of(context).textTheme.bodySmall),
          const SizedBox(width: 24),
          Text('Filas:', style: Theme.of(context).textTheme.bodySmall),
          const SizedBox(width: 8),
          DropdownButton<int>(
            value: _opcionesPorPagina.contains(pagina.porPagina) ? pagina.porPagina : 20,
            underline: const SizedBox.shrink(),
            isDense: true,
            items: [
              for (final cantidad in _opcionesPorPagina) DropdownMenuItem(value: cantidad, child: Text('$cantidad')),
            ],
            onChanged: (valor) {
              if (valor != null) notifier.cambiarPorPagina(valor);
            },
          ),
          const SizedBox(width: 24),
          TextButton(
            onPressed: pagina.pagina > 1 ? () => notifier.irAPagina(pagina.pagina - 1) : null,
            child: const Text('Anterior'),
          ),
          const SizedBox(width: 8),
          Text('Página ${pagina.pagina} de ${pagina.totalPaginas}', style: Theme.of(context).textTheme.bodySmall),
          const SizedBox(width: 8),
          TextButton(
            onPressed: pagina.pagina < pagina.totalPaginas ? () => notifier.irAPagina(pagina.pagina + 1) : null,
            child: const Text('Siguiente'),
          ),
        ],
      ),
    );
  }
}
