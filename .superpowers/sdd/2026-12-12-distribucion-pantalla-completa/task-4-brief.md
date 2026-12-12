### Task 4: QA E2E con el nuevo detalle del día

**Files:**
- Modify: `QA/ayudas/pantallas.ts` (`CuadriculaDelCalendario.abrirDia`, `DialogoDelDia`)
- Test: `QA/pruebas/08-calendario.spec.ts`, `QA/pruebas/09-ausencias-y-horas-extra.spec.ts` y todas las demás

**Interfaces:**
- Produces: `DialogoDelDia` se renombra a `DetalleDelDia`. Su raíz es `this.pagina.getByRole('alertdialog').or(<panel con etiqueta 'Detalle del día'>)`: comprobar con el inspector qué rol y nombre le da Flutter web al `Semantics` (`getByRole('group', { name: 'Detalle del día' })` o `getByLabel`). `cerrar()` hace clic en "Cerrar" solo si es diálogo; si es panel, no hace nada. A 1280 px la pantalla Calendario usa el panel y la tarjeta de Inicio usa el diálogo.

- [ ] **Paso 1:** correr `.\QA\correr.ps1 -Pruebas 08-calendario,09-ausencias-y-horas-extra` y anotar qué falla, que debería ser lo que busca el `alertdialog`.
- [ ] **Paso 2:** actualizar el Page Object como dice Interfaces y renombrar sus usos en las specs.
- [ ] **Paso 3:** agregar a `08-calendario.spec.ts` `'el detalle del día se ve al lado en la pantalla Calendario'`: abrir un día con alguien fuera → el panel muestra su nombre y no hay `alertdialog`.
- [ ] **Paso 4:** correr `.\QA\correr.ps1` completo. Esperado: las specs 01–14 más la nueva, en verde.
- [ ] **Paso 5:** commit `test(qa): detalle del día como panel o diálogo` y push.
