// Patrón Tabla de búsqueda (lookup table): cada tipo de evento se asocia a su estilo (etiqueta, icono y colores)
// en un solo lugar; las vistas piden `estiloDeTipo` y nunca fijan colores propios.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';

/// Cómo se pinta un tipo de evento: texto, icono y colores de fondo y de letra.
class EstiloEvento {
  final String etiqueta;
  final IconData icono;
  final Color fondo;
  final Color texto;

  const EstiloEvento({required this.etiqueta, required this.icono, required this.fondo, required this.texto});
}

const _estiloPermiso = EstiloEvento(
  etiqueta: 'Permiso',
  icono: Icons.schedule,
  fondo: colorTerciarioSuave,
  texto: colorTerciarioOscuro,
);

const _estilos = {
  'vacaciones': EstiloEvento(
    etiqueta: 'Vacaciones',
    icono: Icons.beach_access,
    fondo: colorSecundarioSuave,
    texto: colorSecundarioOscuro,
  ),
  'permiso_dia': _estiloPermiso,
  'permiso_horas': _estiloPermiso,
  'ausencia': EstiloEvento(
    etiqueta: 'Ausencia',
    icono: Icons.person_off,
    fondo: colorErrorSuave,
    texto: colorErrorOscuro,
  ),
  'tardanza': EstiloEvento(
    etiqueta: 'Tardanza',
    icono: Icons.alarm,
    fondo: colorTardanzaSuave,
    texto: colorTardanzaOscuro,
  ),
  'horas_extra': EstiloEvento(
    etiqueta: 'Horas extra',
    icono: Icons.more_time,
    fondo: colorPrimarioSuave,
    texto: colorPrimario,
  ),
  'feriado': EstiloEvento(
    etiqueta: 'Feriado',
    icono: Icons.flag,
    fondo: colorAdvertenciaSuave,
    texto: colorAdvertenciaOscuro,
  ),
};

const _estiloNeutro = EstiloEvento(
  etiqueta: 'Evento',
  icono: Icons.event,
  fondo: colorNeutroSuave,
  texto: colorNeutroOscuro,
);

/// Estilo del tipo de evento (como lo envía la API); un tipo desconocido recibe uno neutro.
EstiloEvento estiloDeTipo(String tipo) => _estilos[tipo] ?? _estiloNeutro;
