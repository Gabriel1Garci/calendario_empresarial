// Patrón Tema centralizado: todos los colores, la tipografía y la forma de los
// controles se definen aquí una sola vez; las pantallas nunca fijan colores propios.

import 'package:material_ui/material_ui.dart';

const Color colorPrimario = Color(0xFF1B365D);
const Color colorSecundario = Color(0xFF00A896);
const Color colorFondo = Color(0xFFF8FAFC);
const Color colorError = Color(0xFFEF4444);

/// Material no tiene un color de "advertencia" en su esquema, por eso va aparte.
const Color colorAdvertencia = Color(0xFFF59E0B);

const double _radioBorde = 12;

/// Tema claro de Gestio Libre.
ThemeData temaGestio() {
  final bordeRedondeado = BorderRadius.circular(_radioBorde);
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
      error: colorError,
      surface: Colors.white,
    ),
    inputDecorationTheme: InputDecorationTheme(
      border: OutlineInputBorder(borderRadius: bordeRedondeado),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size.fromHeight(48),
        shape: RoundedRectangleBorder(borderRadius: bordeRedondeado),
      ),
    ),
    cardTheme: CardThemeData(
      color: Colors.white,
      elevation: 1,
      shape: RoundedRectangleBorder(borderRadius: bordeRedondeado),
    ),
  );
}
