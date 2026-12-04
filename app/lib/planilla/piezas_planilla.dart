// Widgets de presentación compartidos por las pestañas Quincenas y XIII mes: las cuatro tarjetas de totales, el
// recuadro de avisos y la tabla con su buscador (nombre o departamento).

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';
import 'planilla_api.dart';
import 'tabla_planilla.dart';

/// Desde este ancho las cuatro tarjetas van en una fila; desde `_anchoDosTarjetas`, de dos en dos.
const _anchoCuatroTarjetas = 900.0;
const _anchoDosTarjetas = 500.0;

/// Las tarjetas Ingresos, Descuentos, Deducciones de ley y Neto (esta última en azul marino).
class TarjetasDeTotales extends StatelessWidget {
  final TotalesPlanilla totales;

  const TarjetasDeTotales({super.key, required this.totales});

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, restricciones) {
      const separacion = 12.0;
      final ancho = restricciones.maxWidth;
      final porFila = ancho >= _anchoCuatroTarjetas ? 4 : (ancho >= _anchoDosTarjetas ? 2 : 1);
      final anchoTarjeta = (ancho - separacion * (porFila - 1)) / porFila;
      return Wrap(
        spacing: separacion,
        runSpacing: separacion,
        children: [
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Ingresos', monto: totales.ingresos),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Descuentos', monto: totales.descuentos),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Deducciones de ley', monto: totales.deducciones),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Neto', monto: totales.neto, destacada: true),
        ],
      );
    },
  );
}

/// Una tarjeta de total; la de Neto va destacada en azul marino.
class _TarjetaTotal extends StatelessWidget {
  final double ancho;
  final String etiqueta;
  final String monto;
  final bool destacada;

  const _TarjetaTotal({required this.ancho, required this.etiqueta, required this.monto, this.destacada = false});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    final color = destacada ? colorTextoSobrePrimario : null;
    return SizedBox(
      width: ancho,
      child: Card(
        color: destacada ? colorPrimario : null,
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(etiqueta, style: tema.labelLarge?.copyWith(color: color)),
              const SizedBox(height: 4),
              Text(
                dinero(monto),
                style: tema.titleLarge?.copyWith(color: color, fontWeight: FontWeight.w700),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Recuadro ámbar con una línea por aviso.
class AvisoPlanilla extends StatelessWidget {
  final List<String> lineas;

  const AvisoPlanilla({super.key, required this.lineas});

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    padding: const EdgeInsets.all(12),
    color: colorAdvertenciaSuave,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [for (final linea in lineas) Text(linea, style: const TextStyle(color: colorAdvertenciaOscuro))],
    ),
  );
}

/// Las líneas de aviso de una planilla (sin salario, sin departamento, neto negativo), sin las de quincenas abiertas.
List<String> lineasDeAvisos(AvisosPlanilla avisos) {
  String nombres(List<PersonaResumen> personas) => personas.map((p) => p.nombreCompleto).join(', ');
  return [
    if (avisos.sinSalario.isNotEmpty) 'Sin salario: ${nombres(avisos.sinSalario)}',
    if (avisos.sinDepartamento.isNotEmpty) 'Sin departamento: ${nombres(avisos.sinDepartamento)}',
    if (avisos.netoNegativo.isNotEmpty) 'Neto negativo: ${nombres(avisos.netoNegativo)}',
  ];
}

/// Buscador por nombre o departamento y la tabla de la planilla; un clic en una fila llama a `alElegir`.
class BuscadorYTabla extends StatefulWidget {
  final List<ReciboResumen> recibos;
  final void Function(ReciboResumen recibo) alElegir;

  const BuscadorYTabla({super.key, required this.recibos, required this.alElegir});

  @override
  State<BuscadorYTabla> createState() => _EstadoBuscadorYTabla();
}

class _EstadoBuscadorYTabla extends State<BuscadorYTabla> {
  final _busqueda = TextEditingController();

  @override
  void dispose() {
    _busqueda.dispose();
    super.dispose();
  }

  /// Filtra por nombre o departamento, sin distinguir mayúsculas.
  List<ReciboResumen> _filtrar() {
    final texto = _busqueda.text.trim().toLowerCase();
    if (texto.isEmpty) return widget.recibos;
    return [
      for (final r in widget.recibos)
        if (r.persona.nombreCompleto.toLowerCase().contains(texto) ||
            (r.departamento ?? '').toLowerCase().contains(texto))
          r,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final filtrados = _filtrar();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            // `container: true`: sin su propio nodo de accesibilidad la tarjeta se fusiona con el campo.
            child: Semantics(
              container: true,
              child: TextField(
                controller: _busqueda,
                onChanged: (_) => setState(() {}),
                decoration: const InputDecoration(
                  labelText: 'Buscar por nombre o departamento',
                  prefixIcon: Icon(Icons.search),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: 12),
        if (filtrados.isEmpty)
          const Text('Nadie coincide con la búsqueda.')
        else
          TablaPlanilla(recibos: filtrados, alElegir: widget.alElegir),
      ],
    );
  }
}
