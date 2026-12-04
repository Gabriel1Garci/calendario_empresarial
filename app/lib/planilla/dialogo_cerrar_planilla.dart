// Patrón Comando con confirmación: pide confirmar el cierre de la quincena. Si la API responde `faltan_datos`
// muestra quién no tiene salario o departamento ("Falta salario: ..."); cualquier otro error, su mensaje.

import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tema.dart';
import 'planilla_api.dart';

/// Diálogo de confirmación del cierre; se cierra con `true` si cerró o hay que recargar.
class DialogoCerrarPlanilla extends StatefulWidget {
  final String titulo;

  /// Texto del botón que confirma ("Cerrar").
  final String textoConfirmar;

  /// Llama a la API; si lanza `ErrorApi` se muestra su mensaje.
  final Future<void> Function() accion;

  const DialogoCerrarPlanilla({super.key, required this.titulo, required this.accion, this.textoConfirmar = 'Cerrar'});

  @override
  State<DialogoCerrarPlanilla> createState() => _EstadoDialogoCerrarPlanilla();
}

class _EstadoDialogoCerrarPlanilla extends State<DialogoCerrarPlanilla> {
  String? _error;
  List<String> _faltantes = const [];
  bool _enviando = false;

  /// Tras un error de la API la planilla pudo cambiar: al cerrar el diálogo se pide recargarla.
  bool _recargarAlCerrar = false;

  /// "Falta salario: Ana" / "Falta departamento: Beto" / "Bono sin recibo: Carla" a partir del `detalle` de `faltan_datos`.
  List<String> _faltantesDe(ErrorApi error) {
    final detalle = error.detalle;
    if (error.codigo != 'faltan_datos' || detalle is! Map<String, dynamic>) return const [];
    return [
      for (final p in PersonaResumen.lista(detalle['sin_salario'])) 'Falta salario: ${p.nombreCompleto}',
      for (final p in PersonaResumen.lista(detalle['sin_departamento'])) 'Falta departamento: ${p.nombreCompleto}',
      for (final p in PersonaResumen.lista(detalle['con_bonos_sin_recibo'])) 'Bono sin recibo: ${p.nombreCompleto}',
    ];
  }

  Future<void> _confirmar() async {
    if (_enviando) return;
    setState(() {
      _enviando = true;
      _error = null;
      _faltantes = const [];
    });
    try {
      await widget.accion();
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      _recargarAlCerrar = true;
      if (mounted) {
        setState(() {
          _error = error.mensaje;
          _faltantes = _faltantesDe(error);
        });
      }
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) => DialogoProtegido(
    enviando: _enviando,
    recargarAlCerrar: _recargarAlCerrar,
    child: AlertDialog(
      title: Text(widget.titulo),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Al cerrar, los montos quedan fijos: ya no se podrán recalcular ni cambiar los bonos.'),
              if (_error != null) ...[
                const SizedBox(height: 12),
                Text(_error!, style: const TextStyle(color: colorError)),
              ],
              for (final linea in _faltantes) Text(linea),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _enviando ? null : () => Navigator.of(context).pop(_recargarAlCerrar),
          child: const Text('Cancelar'),
        ),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _enviando ? null : _confirmar,
          child: Text(widget.textoConfirmar),
        ),
      ],
    ),
  );
}
