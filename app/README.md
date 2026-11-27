# Gestio Libre (app web)

Aplicación Flutter web de Gestio Libre. Habla con la API por la ruta relativa `/api`.

Compilar (nginx sirve `build/web`; el flag evita cargar CanvasKit desde un CDN, que la CSP bloquea):

    flutter build web --release --no-web-resources-cdn

Pruebas: `flutter test`.
