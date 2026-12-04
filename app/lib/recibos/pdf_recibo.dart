// Patrón Constructor de documento: `pdfDeRecibo` dibuja el `ModeloRecibo` (el mismo que usa la pantalla) con el
// paquete `pdf`. Es una función pura: recibe la fuente (Plus Jakarta Sans, para tildes y ñ) y devuelve los bytes.
// Sin QR, MITRADEL, ACH, firma ni aportes patronales; esquinas rectas como el resto de la app.

import 'dart:typed_data';

import 'package:pdf/pdf.dart';
import 'package:pdf/widgets.dart' as pw;

import '../planilla/planilla_api.dart';
import 'modelo_recibo.dart';

const _azulMarino = PdfColor.fromInt(0xFF1B365D);
const _gris = PdfColor.fromInt(0xFF475569);
const _grisClaro = PdfColor.fromInt(0xFFE2E8F0);

/// El recibo como PDF; `fuente` son los bytes de la fuente TrueType de la app.
Future<Uint8List> pdfDeRecibo(ReciboPlanilla recibo, {required ByteData fuente}) async {
  final modelo = ModeloRecibo.desde(recibo);
  final letra = pw.Font.ttf(fuente);
  final documento = pw.Document(title: '${modelo.titulo} ${modelo.periodo}', author: modelo.empresa);
  documento.addPage(
    pw.MultiPage(
      pageTheme: pw.PageTheme(
        pageFormat: PdfPageFormat.a4,
        margin: const pw.EdgeInsets.all(36),
        theme: pw.ThemeData.withFont(base: letra, bold: letra, italic: letra, boldItalic: letra),
      ),
      build: (_) => [
        _encabezado(modelo),
        pw.SizedBox(height: 14),
        _persona(modelo),
        pw.SizedBox(height: 14),
        if (modelo.quincenasDecimo != null) _decimo(modelo) else _ingresosYDescuentos(modelo),
        pw.SizedBox(height: 14),
        _neto(modelo),
        if (modelo.saldoVacaciones != null)
          pw.Padding(padding: const pw.EdgeInsets.only(top: 10), child: pw.Text(modelo.saldoVacaciones!)),
        if (modelo.notaEstimado != null)
          pw.Padding(
            padding: const pw.EdgeInsets.only(top: 10),
            child: pw.Text(modelo.notaEstimado!, style: const pw.TextStyle(fontSize: 9, color: _gris)),
          ),
      ],
    ),
  );
  return documento.save();
}

pw.Widget _encabezado(ModeloRecibo m) => pw.Container(
  width: double.infinity,
  color: _azulMarino,
  padding: const pw.EdgeInsets.all(14),
  child: pw.Column(
    crossAxisAlignment: pw.CrossAxisAlignment.start,
    children: [
      pw.Text(m.empresa, style: const pw.TextStyle(fontSize: 16, color: PdfColors.white)),
      if (m.ruc != null) pw.Text(m.ruc!, style: const pw.TextStyle(fontSize: 9, color: PdfColors.white)),
      pw.SizedBox(height: 8),
      pw.Text('${m.titulo} · ${m.periodo}', style: const pw.TextStyle(fontSize: 12, color: PdfColors.white)),
    ],
  ),
);

pw.Widget _persona(ModeloRecibo m) => pw.Container(
  width: double.infinity,
  padding: const pw.EdgeInsets.all(12),
  decoration: pw.BoxDecoration(border: pw.Border.all(color: _grisClaro)),
  child: pw.Column(
    crossAxisAlignment: pw.CrossAxisAlignment.start,
    children: [
      pw.Text(m.persona, style: const pw.TextStyle(fontSize: 13)),
      pw.SizedBox(height: 4),
      pw.Wrap(
        spacing: 16,
        runSpacing: 2,
        children: [for (final d in m.datosDePersona) pw.Text(d, style: const pw.TextStyle(fontSize: 9, color: _gris))],
      ),
    ],
  ),
);

pw.Widget _titulo(String texto) => pw.Container(
  width: double.infinity,
  color: _grisClaro,
  padding: const pw.EdgeInsets.symmetric(horizontal: 8, vertical: 4),
  child: pw.Text(texto, style: const pw.TextStyle(fontSize: 10)),
);

pw.Widget _fila(String concepto, String monto, {double sangria = 0, double tamano = 10, PdfColor? color}) => pw.Padding(
  padding: pw.EdgeInsets.only(left: 8 + sangria, right: 8, top: 3),
  child: pw.Row(
    mainAxisAlignment: pw.MainAxisAlignment.spaceBetween,
    crossAxisAlignment: pw.CrossAxisAlignment.start,
    children: [
      pw.Expanded(
        child: pw.Text(
          concepto,
          style: pw.TextStyle(fontSize: tamano, color: color),
        ),
      ),
      pw.Text(
        dinero(monto),
        style: pw.TextStyle(fontSize: tamano, color: color),
      ),
    ],
  ),
);

List<pw.Widget> _filas(List<FilaMonto> filas, {double sangria = 0}) => [
  for (final f in filas) ...[
    _fila(f.concepto, f.monto, sangria: sangria),
    if (f.nota != null)
      pw.Padding(
        padding: pw.EdgeInsets.only(left: 8 + sangria),
        child: pw.Text(f.nota!, style: const pw.TextStyle(fontSize: 8, color: _gris)),
      ),
    if (f.cantidadRegistros > 0)
      pw.Padding(
        padding: pw.EdgeInsets.only(left: 8 + sangria),
        child: pw.Text(textoDeRegistros(f.cantidadRegistros), style: const pw.TextStyle(fontSize: 8, color: _gris)),
      ),
    ..._filas(f.subfilas, sangria: sangria + 10),
  ],
];

pw.Widget _total(String etiqueta, String monto) => pw.Container(
  margin: const pw.EdgeInsets.only(top: 6),
  decoration: const pw.BoxDecoration(
    border: pw.Border(top: pw.BorderSide(color: _grisClaro)),
  ),
  child: _fila(etiqueta, monto),
);

pw.Widget _ingresosYDescuentos(ModeloRecibo m) => pw.Row(
  crossAxisAlignment: pw.CrossAxisAlignment.start,
  children: [
    pw.Expanded(
      child: pw.Column(
        crossAxisAlignment: pw.CrossAxisAlignment.start,
        children: [_titulo('Ingresos'), ..._filas(m.ingresos), _total('Total ingresos', m.totalIngresos)],
      ),
    ),
    pw.SizedBox(width: 16),
    pw.Expanded(child: _deduccionesYDescuentos(m)),
  ],
);

pw.Widget _deduccionesYDescuentos(ModeloRecibo m) => pw.Column(
  crossAxisAlignment: pw.CrossAxisAlignment.start,
  children: [
    if (m.descuentos.isNotEmpty) ...[
      _titulo('Descuentos'),
      ..._filas(m.descuentos),
      _total('Total descuentos', m.totalDescuentos),
      pw.SizedBox(height: 10),
    ],
    _titulo('Deducciones de ley'),
    ..._filas(m.deducciones),
  ],
);

pw.Widget _decimo(ModeloRecibo m) => pw.Column(
  crossAxisAlignment: pw.CrossAxisAlignment.start,
  children: [
    _titulo('Devengado por quincena'),
    for (final q in m.quincenasDecimo!)
      pw.Padding(
        padding: const pw.EdgeInsets.only(left: 8, right: 8, top: 3),
        child: pw.Row(
          children: [
            pw.Expanded(child: pw.Text(q.quincena, style: const pw.TextStyle(fontSize: 10))),
            if (q.estimado)
              pw.Container(
                color: _grisClaro,
                margin: const pw.EdgeInsets.only(right: 10),
                padding: const pw.EdgeInsets.symmetric(horizontal: 6, vertical: 1),
                child: pw.Text('estimado', style: const pw.TextStyle(fontSize: 8, color: _gris)),
              ),
            pw.Text(dinero(q.monto), style: const pw.TextStyle(fontSize: 10)),
          ],
        ),
      ),
    if (m.formulaDecimo != null)
      pw.Padding(padding: const pw.EdgeInsets.only(top: 8, left: 8), child: pw.Text(m.formulaDecimo!)),
    pw.SizedBox(height: 12),
    _deduccionesYDescuentos(m),
  ],
);

pw.Widget _neto(ModeloRecibo m) => pw.Container(
  width: double.infinity,
  color: _azulMarino,
  padding: const pw.EdgeInsets.all(14),
  child: pw.Row(
    mainAxisAlignment: pw.MainAxisAlignment.spaceBetween,
    children: [
      pw.Text('Neto a recibir', style: const pw.TextStyle(fontSize: 12, color: PdfColors.white)),
      pw.Text(dinero(m.neto), style: const pw.TextStyle(fontSize: 18, color: PdfColors.white)),
    ],
  ),
);
