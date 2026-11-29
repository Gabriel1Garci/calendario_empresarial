// Pruebas del texto que lee un lector de pantalla para cada día del calendario (funciones puras).

import 'package:flutter_test/flutter_test.dart';

import 'package:app/calendario/calendario_api.dart';
import 'package:app/calendario/etiqueta_dia.dart';

EventoCalendario _evento(int personaId, {String tipo = 'vacaciones'}) => EventoCalendario(
  tipo: tipo,
  personaId: personaId,
  persona: 'Persona $personaId',
  departamento: 'Ventas',
  fechas: [DateTime(2027, 3, 2)],
  esMio: false,
);

void main() {
  final dia = DateTime(2027, 3, 2);

  test('nadie_1_persona_y_varias', () {
    expect(etiquetaDelDia(dia, CalendarioEquipo()), '2 de marzo, nadie fuera');
    expect(etiquetaDelDia(dia, CalendarioEquipo(eventos: [_evento(1)])), '2 de marzo, 1 persona fuera');
    expect(
      etiquetaDelDia(dia, CalendarioEquipo(eventos: [_evento(1), _evento(2), _evento(3)])),
      '2 de marzo, 3 personas fuera',
    );
  });

  test('cuenta_personas_distintas_y_no_eventos', () {
    final calendario = CalendarioEquipo(
      eventos: [
        _evento(1),
        _evento(1, tipo: 'permiso_dia'),
        _evento(2),
      ],
    );
    expect(personasFuera(calendario.eventosDe(dia)), 2);
    expect(etiquetaDelDia(dia, calendario), '2 de marzo, 2 personas fuera');
  });

  test('agrega_feriado_y_cupo_lleno', () {
    final calendario = CalendarioEquipo(
      feriados: {DateTime(2027, 3, 2): 'Carnaval'},
      dias: {DateTime(2027, 3, 2): DiaCalendario(fecha: dia, laborable: true, lleno: true)},
      eventos: [_evento(1)],
    );
    expect(etiquetaDelDia(dia, calendario), '2 de marzo, 1 persona fuera, feriado: Carnaval, cupo lleno');
  });

  test('detallada_lista_personas_tipos_y_horarios', () {
    EventoCalendario evento(int id, String tipo, {String? inicio, String? fin, bool mio = false}) => EventoCalendario(
      tipo: tipo,
      personaId: id,
      persona: 'Persona $id',
      departamento: 'Ventas',
      fechas: [dia],
      horaInicio: inicio,
      horaFin: fin,
      esMio: mio,
    );
    String etiqueta(List<EventoCalendario> eventos, {bool feriado = false, bool lleno = false}) => etiquetaDelDia(
      dia,
      CalendarioEquipo(
        feriados: {if (feriado) dia: 'Carnaval'},
        dias: {if (lleno) dia: DiaCalendario(fecha: dia, laborable: true, lleno: true)},
        eventos: eventos,
      ),
      detallada: true,
    );

    expect(etiqueta([]), '2 de marzo, nadie fuera');
    expect(
      etiqueta([evento(1, 'permiso_horas', inicio: '09:00', fin: '11:00')]),
      '2 de marzo, 1 persona fuera: Persona 1, Permiso 09:00 – 11:00',
    );
    expect(
      etiqueta([evento(1, 'permiso_horas', inicio: '09:00', fin: '11:00', mio: true)]),
      '2 de marzo, 1 persona fuera: Mi permiso 09:00 – 11:00',
    );
    expect(
      etiqueta([evento(1, 'vacaciones'), evento(2, 'permiso_dia', mio: true)]),
      '2 de marzo, 2 personas fuera: Mi permiso; Persona 1, Vacaciones',
    );
    expect(
      etiqueta([evento(1, 'vacaciones')], feriado: true, lleno: true),
      '2 de marzo, 1 persona fuera: Persona 1, Vacaciones, feriado: Carnaval, cupo lleno',
    );
  });

  test('el_primero_de_mes_y_diciembre', () {
    expect(etiquetaDelDia(DateTime(2026, 12, 1), CalendarioEquipo()), '1 de diciembre, nadie fuera');
  });
}
