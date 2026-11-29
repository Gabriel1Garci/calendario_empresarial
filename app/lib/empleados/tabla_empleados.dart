// Widget de presentación: la tabla de empleados (nombre con iniciales, departamento y saldo como etiquetas,
// botones de acción). Llena el ancho disponible y, si no cabe, se desplaza en horizontal.

import 'package:material_ui/material_ui.dart';

import '../feriados/feriados_api.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'circulo_iniciales.dart';
import 'empleados_api.dart';

class TablaEmpleados extends StatelessWidget {
  final List<Empleado> empleados;

  /// Id de la persona con sesión: sus datos laborales los cambia el Administrador, no ella.
  final int? idDeLaSesion;
  final void Function(Empleado) alAbrirDatosLaborales;
  final void Function(Empleado) alAbrirAjusteSaldo;

  const TablaEmpleados({
    super.key,
    required this.empleados,
    required this.idDeLaSesion,
    required this.alAbrirDatosLaborales,
    required this.alAbrirAjusteSaldo,
  });

  DataRow _fila(Empleado empleado) {
    final saldo = empleado.saldo;
    final departamento = empleado.departamento;
    return DataRow(
      cells: [
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              CirculoIniciales(nombreCompleto: empleado.nombreCompleto),
              const SizedBox(width: 12),
              Text(empleado.nombreCompleto),
            ],
          ),
        ),
        DataCell(Text(empleado.cedula)),
        DataCell(
          departamento == null
              ? const Text('—')
              : EtiquetaSuave(texto: departamento, fondo: colorPrimarioSuave, colorTexto: colorPrimario),
        ),
        DataCell(Text(empleado.fechaIngreso == null ? '—' : fechaParaPersonas(DateTime.parse(empleado.fechaIngreso!)))),
        DataCell(Text(empleado.salarioMensual ?? '—')),
        DataCell(
          saldo.esNegativo
              ? EtiquetaSuave(
                  texto: saldo.disponibles,
                  fondo: colorErrorSuave,
                  colorTexto: colorErrorOscuro,
                )
              : EtiquetaSuave(texto: saldo.disponibles, fondo: colorSecundarioSuave, colorTexto: colorSecundarioOscuro),
        ),
        DataCell(Text(saldo.tomados)),
        DataCell(Text(saldo.enTramite)),
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              // Los datos laborales propios los cambia el Administrador (la API también lo impide).
              if (empleado.id != idDeLaSesion) ...[
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => alAbrirDatosLaborales(empleado),
                  child: const Text('Datos laborales'),
                ),
                const SizedBox(width: 8),
              ],
              OutlinedButton(
                style: estiloBotonRecuadroEditar(),
                onPressed: () => alAbrirAjusteSaldo(empleado),
                child: const Text('Ajustar saldo'),
              ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, restricciones) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: ConstrainedBox(
          constraints: BoxConstraints(minWidth: restricciones.maxWidth),
          child: DataTable(
            columnSpacing: 28,
            horizontalMargin: 20,
            headingRowColor: const WidgetStatePropertyAll(colorEncabezadoTabla),
            columns: const [
              DataColumn(label: Text('Nombre')),
              DataColumn(label: Text('Cédula')),
              DataColumn(label: Text('Departamento')),
              DataColumn(label: Text('Ingreso')),
              DataColumn(label: Text('Salario')),
              DataColumn(label: Text('Disponibles')),
              DataColumn(label: Text('Tomados')),
              DataColumn(label: Text('En trámite')),
              DataColumn(label: Text('Acciones')),
            ],
            rows: [for (final empleado in empleados) _fila(empleado)],
          ),
        ),
      ),
    );
  }
}
