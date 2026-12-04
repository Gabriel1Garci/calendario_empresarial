// Widget de presentación: el recibo de una persona (quincena o XIII mes) con su botón "Descargar PDF". Lo usan
// "Mis recibos" y el detalle de RRHH de una planilla cerrada o de XIII mes. Dibuja el `ModeloRecibo`
// (Stitch "Recibo Digital de Pago" y "Recibo de XIII mes"): encabezado, Ingresos y Deducciones lado a lado, Neto oscuro.

import 'package:flutter/services.dart' show rootBundle;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../descargas/guardar_archivo.dart';
import '../planilla/planilla_api.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'modelo_recibo.dart';
import 'pdf_recibo.dart';

const _rutaFuente = 'assets/fuentes/PlusJakartaSans-Variable.ttf';

/// Desde este ancho Ingresos y Deducciones van lado a lado; por debajo, uno sobre otro.
const _anchoLadoALado = 560.0;

/// Nombre del archivo del PDF: `recibo-<inicio>-<cedula>.pdf`.
String nombreDelPdf(ReciboPlanilla recibo) => 'recibo-${recibo.planilla.inicio}-${recibo.cedula}.pdf';

/// El recibo completo con el botón de descarga; se desplaza si no cabe.
class VistaRecibo extends ConsumerStatefulWidget {
  final ReciboPlanilla recibo;

  const VistaRecibo({super.key, required this.recibo});

  @override
  ConsumerState<VistaRecibo> createState() => _EstadoVistaRecibo();
}

class _EstadoVistaRecibo extends ConsumerState<VistaRecibo> {
  String? _error;
  bool _descargando = false;

  Future<void> _descargar() async {
    setState(() {
      _descargando = true;
      _error = null;
    });
    try {
      final fuente = await rootBundle.load(_rutaFuente);
      final bytes = await pdfDeRecibo(widget.recibo, fuente: fuente);
      await ref.read(guardarArchivoProvider).guardar(nombreDelPdf(widget.recibo), bytes, 'application/pdf');
    } on UnsupportedError catch (error) {
      if (mounted) setState(() => _error = error.message);
    } catch (_) {
      if (mounted) setState(() => _error = 'No se pudo generar el PDF.');
    } finally {
      if (mounted) setState(() => _descargando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final modelo = ModeloRecibo.desde(widget.recibo);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Encabezado(modelo: modelo),
        const SizedBox(height: 12),
        _DatosDePersona(modelo: modelo),
        for (final aviso in widget.recibo.advertencias)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(aviso, style: const TextStyle(color: colorAdvertenciaOscuro)),
          ),
        const SizedBox(height: 16),
        if (modelo.quincenasDecimo != null) ...[
          _TablaDecimo(modelo: modelo),
          const SizedBox(height: 16),
          _Bloque(
            titulo: 'Deducciones de ley',
            filas: modelo.deducciones,
            total: modelo.totalDeducciones == null ? null : ('Total deducciones', modelo.totalDeducciones!),
          ),
        ] else
          _IngresosYDeducciones(modelo: modelo),
        const SizedBox(height: 16),
        _Neto(modelo: modelo),
        if (modelo.saldoVacaciones != null)
          Padding(padding: const EdgeInsets.only(top: 12), child: Text(modelo.saldoVacaciones!)),
        if (modelo.notaEstimado != null)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: Text(modelo.notaEstimado!, style: Theme.of(context).textTheme.bodySmall),
          ),
        if (_error != null)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: Text(_error!, style: const TextStyle(color: colorError)),
          ),
        const SizedBox(height: 16),
        FilledButton.icon(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _descargando ? null : _descargar,
          icon: const Icon(Icons.download),
          label: const Text('Descargar PDF'),
        ),
      ],
    );
  }
}

class _Encabezado extends StatelessWidget {
  final ModeloRecibo modelo;

  const _Encabezado({required this.modelo});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    return Container(
      width: double.infinity,
      color: colorPrimario,
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(modelo.empresa, style: tema.titleMedium?.copyWith(color: colorTextoSobrePrimario)),
          if (modelo.ruc != null) Text(modelo.ruc!, style: tema.bodySmall?.copyWith(color: colorTextoSobrePrimario)),
          const SizedBox(height: 8),
          Text(
            '${modelo.titulo} · ${modelo.periodo}',
            style: tema.bodyMedium?.copyWith(color: colorTextoSobrePrimario),
          ),
        ],
      ),
    );
  }
}

class _DatosDePersona extends StatelessWidget {
  final ModeloRecibo modelo;

  const _DatosDePersona({required this.modelo});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(modelo.persona, style: tema.titleMedium),
        const SizedBox(height: 4),
        Text(modelo.datosDePersona.join(' · '), style: tema.bodyMedium),
      ],
    );
  }
}

class _IngresosYDeducciones extends StatelessWidget {
  final ModeloRecibo modelo;

  const _IngresosYDeducciones({required this.modelo});

  @override
  Widget build(BuildContext context) {
    final ingresos = _Bloque(
      titulo: 'Ingresos',
      filas: modelo.ingresos,
      total: ('Total ingresos', modelo.totalIngresos),
    );
    final derecha = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (modelo.descuentos.isNotEmpty) ...[
          _Bloque(titulo: 'Descuentos', filas: modelo.descuentos, total: ('Total descuentos', modelo.totalDescuentos)),
          const SizedBox(height: 16),
        ],
        _Bloque(
          titulo: 'Deducciones de ley',
          filas: modelo.deducciones,
          total: modelo.totalDeducciones == null ? null : ('Total deducciones', modelo.totalDeducciones!),
        ),
      ],
    );
    return LayoutBuilder(
      builder: (context, restricciones) => restricciones.maxWidth >= _anchoLadoALado
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: ingresos),
                const SizedBox(width: 16),
                Expanded(child: derecha),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [ingresos, const SizedBox(height: 16), derecha],
            ),
    );
  }
}

/// Una sección con título, filas de concepto y monto, y un total opcional.
class _Bloque extends StatelessWidget {
  final String titulo;
  final List<FilaMonto> filas;
  final (String, String)? total;

  const _Bloque({required this.titulo, required this.filas, required this.total});

  List<Widget> _filas(BuildContext context, List<FilaMonto> filas, double sangria) => [
    for (final f in filas) ...[
      Padding(
        padding: EdgeInsets.only(left: sangria, top: 4),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(child: Text(f.concepto)),
            const SizedBox(width: 8),
            Text(dinero(f.monto)),
          ],
        ),
      ),
      if (f.nota != null)
        Padding(
          padding: EdgeInsets.only(left: sangria),
          child: Text(f.nota!, style: Theme.of(context).textTheme.bodySmall),
        ),
      ..._filas(context, f.subfilas, sangria + 16),
    ],
  ];

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          width: double.infinity,
          color: colorNeutroSuave,
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
          child: Text(titulo, style: tema.titleSmall),
        ),
        if (filas.isEmpty) const Padding(padding: EdgeInsets.only(top: 4), child: Text('—')),
        ..._filas(context, filas, 8),
        if (total != null) ...[
          const Divider(height: 16),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            child: Row(
              children: [
                Expanded(child: Text(total!.$1, style: tema.titleSmall)),
                Text(dinero(total!.$2), style: tema.titleSmall),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

/// "Devengado por quincena": las 8 quincenas con su monto, las estimadas con una etiqueta gris, y la fórmula.
class _TablaDecimo extends StatelessWidget {
  final ModeloRecibo modelo;

  const _TablaDecimo({required this.modelo});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          width: double.infinity,
          color: colorNeutroSuave,
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
          child: Text('Devengado por quincena', style: tema.titleSmall),
        ),
        for (final q in modelo.quincenasDecimo!)
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 6, 8, 0),
            child: Row(
              children: [
                Expanded(child: Text(q.quincena)),
                if (q.estimado) ...[
                  const EtiquetaSuave(texto: 'estimado', fondo: colorNeutroSuave, colorTexto: colorNeutroOscuro),
                  const SizedBox(width: 8),
                ],
                Text(dinero(q.monto)),
              ],
            ),
          ),
        if (modelo.formulaDecimo != null)
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 12, 8, 0),
            child: Text(modelo.formulaDecimo!, style: tema.titleSmall),
          ),
      ],
    );
  }
}

class _Neto extends StatelessWidget {
  final ModeloRecibo modelo;

  const _Neto({required this.modelo});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    return Container(
      width: double.infinity,
      color: colorPrimario,
      padding: const EdgeInsets.all(16),
      child: Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 12,
        children: [
          Text('Neto a recibir', style: tema.titleMedium?.copyWith(color: colorTextoSobrePrimario)),
          Text(
            dinero(modelo.neto),
            style: tema.headlineSmall?.copyWith(color: colorTextoSobrePrimario, fontWeight: FontWeight.w700),
          ),
        ],
      ),
    );
  }
}
