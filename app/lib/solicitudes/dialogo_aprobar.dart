// Patrón Formulario controlado: diálogo para aprobar una solicitud. Muestra el resumen, el interruptor de goce
// en permisos, el aviso de saldo negativo y, en RRHH, el aviso de total fuera (ambos informan pero no bloquean).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tema.dart';
import 'solicitudes_api.dart';

/// Se cierra con `true` si aprobó o si la API rechazó la aprobación (la bandeja ya cambió y hay que recargarla).
class DialogoAprobar extends ConsumerStatefulWidget {
  final Solicitud solicitud;

  /// `true` en la aprobación final de RRHH; `false` en la del supervisor.
  final bool esRrhh;

  const DialogoAprobar({super.key, required this.solicitud, required this.esRrhh});

  @override
  ConsumerState<DialogoAprobar> createState() => _EstadoDialogoAprobar();
}

class _EstadoDialogoAprobar extends ConsumerState<DialogoAprobar> {
  late bool _conGoce = widget.solicitud.conGoce ?? true;
  String? _error;
  bool _enviando = false;

  /// Tras un 409 la solicitud ya no está como la mostraba la bandeja: al cerrar se pide recargarla.
  bool _recargarAlCerrar = false;

  /// Cualquier error de la API: al cerrar (aunque sea con Esc) se pide recargar la bandeja.
  bool _huboErrorDeApi = false;

  /// Solo los permisos llevan goce de sueldo; las vacaciones no envían `con_goce`.
  bool get _esPermiso => widget.solicitud.tipo != 'vacaciones';

  Future<void> _aprobar() async {
    setState(() {
      _enviando = true;
      _error = null;
    });
    final api = ref.read(solicitudesApiProvider);
    final goce = _esPermiso ? _conGoce : null;
    try {
      if (widget.esRrhh) {
        await api.aprobarRrhh(widget.solicitud.id, conGoce: goce);
      } else {
        await api.aprobarSupervisor(widget.solicitud.id, conGoce: goce);
      }
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      _huboErrorDeApi = true;
      _recargarAlCerrar = error.estado == 409;
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final solicitud = widget.solicitud;
    final aviso = solicitud.avisoTotal;
    final avisoSaldo = solicitud.avisoSaldo;
    final colores = Theme.of(context).colorScheme;
    return DialogoProtegido(
      enviando: _enviando,
      recargarAlCerrar: _huboErrorDeApi,
      child: AlertDialog(
        title: const Text('Aprobar solicitud'),
        content: SizedBox(
          width: 420,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(solicitud.solicitante.nombre, style: Theme.of(context).textTheme.titleMedium),
                Text(
                  '${solicitud.departamento.nombre} · ${etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo}',
                ),
                Text(solicitud.textoDeFechas),
                if (solicitud.comentario != null && solicitud.comentario!.isNotEmpty)
                  Text('Comentario: ${solicitud.comentario}'),
                if (_esPermiso)
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Con goce de sueldo'),
                    value: _conGoce,
                    onChanged: _enviando ? null : (valor) => setState(() => _conGoce = valor),
                  ),
                if (widget.esRrhh && aviso != null)
                  Container(
                    width: double.infinity,
                    margin: const EdgeInsets.only(top: 12),
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: colores.tertiaryContainer,
                      border: Border.all(color: colores.tertiary),
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: Text(
                      'Si la apruebas: ${aviso.texto}.',
                      style: TextStyle(color: colores.onTertiaryContainer),
                    ),
                  ),
                // Solo informa: aprobar con saldo negativo se permite (vacaciones adelantadas).
                if (avisoSaldo != null && avisoSaldo.negativo)
                  Container(
                    width: double.infinity,
                    margin: const EdgeInsets.only(top: 12),
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: colores.errorContainer,
                      border: Border.all(color: colores.error),
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: Text(avisoSaldo.texto, style: TextStyle(color: colores.onErrorContainer)),
                  ),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Text(_error!, style: TextStyle(color: colores.error)),
                  ),
              ],
            ),
          ),
        ),
        actions: [
          // Con un error de cupo o de estado ya no tiene sentido reintentar: solo se cierra (y se recarga).
          if (_recargarAlCerrar)
            TextButton(onPressed: () => Navigator.of(context).pop(true), child: const Text('Cerrar'))
          else ...[
            TextButton(
              onPressed: _enviando ? null : () => Navigator.of(context).pop(_huboErrorDeApi),
              child: const Text('Cancelar'),
            ),
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: _enviando ? null : _aprobar,
              child: const Text('Aprobar'),
            ),
          ],
        ],
      ),
    );
  }
}
