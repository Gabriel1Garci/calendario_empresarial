// Pruebas de la proporción de la barra de Disponibles y de la duración que muestra la tabla de solicitudes.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/mi_portal/duracion_solicitud.dart';
import 'package:app/mi_portal/proporcion_disponible.dart';
import 'package:app/saldo/saldo_api.dart';
import 'package:app/solicitudes/solicitudes_api.dart';

SaldoDias _saldo({String acumulados = '30', String ajustes = '0', String disponibles = '15'}) => SaldoDias(
  acumulados: acumulados,
  tomados: '0',
  enTramite: '0',
  ajustes: ajustes,
  disponibles: disponibles,
  disponiblesEnteros: 0,
);

Solicitud _solicitud({
  String tipo = 'vacaciones',
  String inicio = '2027-03-01',
  String fin = '2027-03-07',
  String? horas,
}) => Solicitud.fromJson({
  'id': 1,
  'solicitante': {'id': 1, 'nombre_completo': 'Sara Jefa'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': tipo,
  'tipo_permiso': null,
  'fecha_inicio': inicio,
  'fecha_fin': fin,
  'hora_inicio': null,
  'hora_fin': null,
  'comentario': null,
  'estado': 'aprobada',
  'con_goce': null,
  'motivo_rechazo': null,
  'mensaje_devolucion': null,
  'dias_de_cupo': 1,
  'horas': horas,
  'enviada_en': '2027-02-01T13:05:00.123',
});

void main() {
  group('proporcionDisponible', () {
    test('caso normal: disponibles entre acumulados', () {
      expect(proporcionDisponible(_saldo()), 0.5);
    });

    test('suma los ajustes a la base', () {
      expect(proporcionDisponible(_saldo(ajustes: '10', disponibles: '20')), 0.5);
    });

    test('saldo negativo: barra vacía', () {
      expect(proporcionDisponible(_saldo(disponibles: '-5')), 0);
    });

    test('sin base (denominador cero o negativo): sin barra', () {
      expect(proporcionDisponible(_saldo(acumulados: '0')), isNull);
      expect(proporcionDisponible(_saldo(acumulados: '5', ajustes: '-5')), isNull);
      expect(proporcionDisponible(_saldo(acumulados: '2', ajustes: '-5')), isNull);
    });

    test('más de 1 se acota a 1', () {
      expect(proporcionDisponible(_saldo(disponibles: '45')), 1);
    });
  });

  group('duracionDeSolicitud', () {
    test('vacaciones cuentan días calendario', () {
      expect(duracionDeSolicitud(_solicitud()), '7 días');
    });

    test('un solo día se escribe en singular', () {
      expect(duracionDeSolicitud(_solicitud(fin: '2027-03-01')), '1 día');
      expect(duracionDeSolicitud(_solicitud(tipo: 'permiso_dia', fin: '2027-03-01')), '1 día');
    });

    test('permiso por horas muestra sus horas', () {
      expect(duracionDeSolicitud(_solicitud(tipo: 'permiso_horas', fin: '2027-03-01', horas: '1.5')), '1.5 horas');
    });

    test('un_permiso_de_una_hora_dice_1_hora', () {
      expect(duracionDeSolicitud(_solicitud(tipo: 'permiso_horas', fin: '2027-03-01', horas: '1')), '1 hora');
      expect(duracionDeSolicitud(_solicitud(tipo: 'permiso_horas', fin: '2027-03-01', horas: '1.0')), '1 hora');
      expect(duracionDeSolicitud(_solicitud(tipo: 'permiso_horas', fin: '2027-03-01', horas: '2')), '2 horas');
    });
  });
}
