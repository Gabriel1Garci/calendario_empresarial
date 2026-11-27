// Widget de presentación: tabla de usuarios con sus acciones. El administrador gestiona todo;
// RRHH la ve de solo lectura y solo puede asignar contraseñas temporales.
// Tras cada acción pide la lista de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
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
        data: (lista) => _Contenido(usuarios: lista),
      ),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<UsuarioAdmin> usuarios;

  const _Contenido({required this.usuarios});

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

  String _estado(UsuarioAdmin usuario) =>
      usuario.bloqueado ? 'Bloqueado' : (usuario.activo ? 'Activo' : 'Inactivo');

  DataRow _fila(BuildContext context, WidgetRef ref, String rolActual, UsuarioAdmin usuario) {
    final api = ref.read(usuariosApiProvider);
    final esAdmin = rolActual == 'admin';
    return DataRow(cells: [
      DataCell(Text(usuario.nombreCompleto)),
      DataCell(Text(usuario.correo)),
      DataCell(Text(usuario.cedula)),
      DataCell(Text(nombresDeRol[usuario.rol] ?? usuario.rol)),
      DataCell(Text(_estado(usuario))),
      DataCell(Row(children: [
        if (esAdmin) ...[
          TextButton(onPressed: () => _abrirFormulario(context, ref, usuario), child: const Text('Editar')),
          if (usuario.activo)
            TextButton(onPressed: () => _confirmarDesactivar(context, ref, usuario), child: const Text('Desactivar'))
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
        if (puedeAsignarContrasenaTemporal(rolActual, usuario.rol))
          TextButton(
            onPressed: () => _abrirContrasenaTemporal(context, ref, usuario),
            child: const Text('Contraseña temporal'),
          ),
      ])),
    ]);
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final rolActual = ref.watch(sesionProvider).value?.rol ?? '';
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text('Usuarios', style: Theme.of(context).textTheme.headlineSmall),
              if (rolActual == 'admin')
                FilledButton(
                  style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                  onPressed: () => _abrirFormulario(context, ref),
                  child: const Text('Nuevo usuario'),
                ),
            ],
          ),
          const SizedBox(height: 16),
          // La tarjeta separa la tabla del fondo con sombra, sin bordes.
          SizedBox(
            width: double.infinity,
            child: Card(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: DataTable(
                  columns: const [
                    DataColumn(label: Text('Nombre')),
                    DataColumn(label: Text('Correo')),
                    DataColumn(label: Text('Cédula')),
                    DataColumn(label: Text('Rol')),
                    DataColumn(label: Text('Estado')),
                    DataColumn(label: Text('Acciones')),
                  ],
                  rows: [for (final usuario in usuarios) _fila(context, ref, rolActual, usuario)],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
