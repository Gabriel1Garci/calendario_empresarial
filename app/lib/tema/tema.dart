// Patrón Tema centralizado: todos los colores, la tipografía y la forma de los
// controles se definen aquí una sola vez; las pantallas nunca fijan colores propios.
// La paleta viene del proyecto de Stitch "Gestio Libre" (sistema de diseño).

import 'package:material_ui/material_ui.dart';

const Color colorPrimario = Color(0xFF1B365D);
const Color colorSecundario = Color(0xFF00A896);
/// Azul cielo del reloj del logo.
const Color colorTerciario = Color(0xFF38BDF8);
const Color colorTexto = Color(0xFF0F172A);
const Color colorFondo = Color(0xFFF8FAFC);
const Color colorError = Color(0xFFEF4444);

/// Fondo de los campos de texto (gris azulado muy claro).
const Color colorRellenoCampo = Color(0xFFF1F5F9);

/// Color de las sombras que separan las cajas del fondo.
const Color colorSombra = Colors.black;

/// Material no tiene un color de "advertencia" en su esquema, por eso va aparte.
const Color colorAdvertencia = Color(0xFFF59E0B);

/// Esquinas rectas: el dueño eligió esquinas sin redondear y sombras en lugar de bordes,
/// en vez del ROUND_EIGHT de Stitch. Las cajas se separan con elevación, no con líneas.
const _formaRecta = RoundedRectangleBorder();

/// Elevación de las tarjetas, diálogos y menús emergentes.
const double _elevacionCaja = 3;

/// Elevación más ligera de las opciones principales (botones primarios, barra superior).
const double _elevacionOpcion = 2;

/// Elevación mínima de controles secundarios (botón con contorno, chips).
const double _elevacionSutil = 1;

/// Tamaño de los botones dentro de diálogos y encabezados (el tema los quiere de ancho completo).
const Size tamanoBotonDialogo = Size(96, 48);

/// Estilo en recuadro para botones de acción dentro de tablas.
ButtonStyle _estiloBotonRecuadro(Color color) => OutlinedButton.styleFrom(
      foregroundColor: color,
      side: BorderSide(color: color, width: 1.2),
      shape: _formaRecta,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
      minimumSize: const Size(0, 32),
      visualDensity: VisualDensity.compact,
    );

/// Estilo en recuadro verde para acciones de edición dentro de tablas (por ejemplo, Editar).
ButtonStyle estiloBotonRecuadroEditar() => _estiloBotonRecuadro(colorSecundario);

/// Estilo en recuadro rojo para acciones destructivas dentro de tablas (por ejemplo, Desactivar).
ButtonStyle estiloBotonRecuadroPeligro() => _estiloBotonRecuadro(colorError);

/// Tema claro de Gestio Libre.
ThemeData temaGestio() {
  return ThemeData(
    useMaterial3: true,
    fontFamily: 'PlusJakartaSans',
    scaffoldBackgroundColor: colorFondo,
    colorScheme: ColorScheme.fromSeed(
      seedColor: colorPrimario,
      brightness: Brightness.light,
    ).copyWith(
      primary: colorPrimario,
      secondary: colorSecundario,
      tertiary: colorTerciario,
      onSurface: colorTexto,
      error: colorError,
      surface: Colors.white,
    ),
    // Campos con fondo y solo una línea inferior: sin caja con contorno.
    inputDecorationTheme: const InputDecorationTheme(
      filled: true,
      fillColor: colorRellenoCampo,
      border: UnderlineInputBorder(),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size.fromHeight(48),
        shape: _formaRecta,
        elevation: _elevacionOpcion,
      ),
    ),
    textButtonTheme: TextButtonThemeData(style: TextButton.styleFrom(shape: _formaRecta)),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(shape: _formaRecta, side: BorderSide.none, elevation: _elevacionSutil),
    ),
    appBarTheme: const AppBarTheme(
      elevation: _elevacionOpcion,
      scrolledUnderElevation: _elevacionOpcion,
      shadowColor: colorSombra,
      backgroundColor: Colors.white,
      surfaceTintColor: Colors.transparent,
    ),
    cardTheme: const CardThemeData(
      color: Colors.white,
      elevation: _elevacionCaja,
      shape: _formaRecta,
      surfaceTintColor: Colors.transparent,
    ),
    dialogTheme: const DialogThemeData(
      elevation: _elevacionCaja,
      shape: _formaRecta,
      surfaceTintColor: Colors.transparent,
    ),
    chipTheme: const ChipThemeData(shape: _formaRecta, side: BorderSide.none, elevation: _elevacionSutil),
    popupMenuTheme: const PopupMenuThemeData(
      elevation: _elevacionCaja,
      shape: _formaRecta,
      surfaceTintColor: Colors.transparent,
    ),
    snackBarTheme: const SnackBarThemeData(shape: _formaRecta),
  );
}
