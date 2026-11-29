// Pruebas de las funciones puras que deciden qué botones y roles muestra la pantalla de usuarios.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/usuarios/roles.dart';

void main() {
  test('roles_que_puede_dar_cada_quien', () {
    expect(rolesQuePuedeDar('admin').toList(), ['colaborador', 'supervisor', 'rrhh', 'gerencia', 'admin']);
    expect(rolesQuePuedeDar('rrhh').toList(), ['colaborador', 'supervisor', 'gerencia']);
    for (final rol in ['colaborador', 'supervisor', 'gerencia', '']) {
      expect(rolesQuePuedeDar(rol), isEmpty, reason: rol);
    }
  });

  test('quien_gestiona_a_quien', () {
    bool gestiona(String actor, String objetivo, {int idObjetivo = 2}) =>
        puedeGestionarUsuario(actor, idActor: 1, idObjetivo: idObjetivo, rolObjetivo: objetivo);

    for (final objetivo in nombresDeRol.keys) {
      expect(gestiona('admin', objetivo), isTrue, reason: 'admin -> $objetivo');
      expect(gestiona('rrhh', objetivo), objetivo != 'admin', reason: 'rrhh -> $objetivo');
      for (final actor in ['colaborador', 'supervisor', 'gerencia']) {
        expect(gestiona(actor, objetivo), isFalse, reason: '$actor -> $objetivo');
      }
    }
    expect(gestiona('admin', 'admin', idObjetivo: 1), isTrue);
    expect(gestiona('rrhh', 'rrhh', idObjetivo: 1), isFalse);
  });

  test('quien_tiene_calendario_y_quien_ve_toda_la_empresa', () {
    expect(rolesConCalendario, {'colaborador', 'supervisor', 'rrhh', 'gerencia'});
    expect(rolesQueVenTodaLaEmpresa, {'rrhh', 'gerencia'});
    expect(rolesConCalendario.contains('admin'), isFalse);
  });
}
