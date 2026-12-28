# Base de desarrollo aprobada: VectorCraft 0.27.0

La base funcional es la etiqueta v0.27.0-riso-approved-20261223. El operador confirmó impresión física correcta con una duplicadora RISO. No se han acreditado todos los tamaños, escala medida, copias ni opciones privadas del controlador.

## Referencias

- Aplicación aprobada: 62ae2d9be1198511dc97a8a56fdcbc8c7c053d23; rama stable/windows-riso-v0.27.0. Los commits posteriores de consolidación añaden documentación/herramientas; no cambian el programa aprobado.
- Biblioteca: 7251bc8eeff03f7e904d61a8219850b7fd6455ea; rama stable/custom-paper-v0.27.0 de brazaletesexiven-dotcom/craft-libs. Todas las dependencias craft-libs comparten esta revisión.
- Fuentes: storytold/craft-fonts, 16bbfc3d451fad51971ca3f2a28c1e69e279b67c.
- Contrato verificable: docs/baselines/v0.27.0-riso-approved-20261223.json. Cargo.lock se conserva.
- Incluye negociación de papel parametrizado, validación de ambas dimensiones/orientación y comprobación GDI de DEVMODE. Conserva prioridad de formularios fijos y no reintenta trabajos.
- El rediseño del diálogo y el selector de rutas nuevo NO están incluidos: se desarrollaron en ramas independientes. No se han integrado durante esta consolidación.

## Reproducción local desde CMD

Requisitos comprobados: Rust/Cargo 1.100.0, MSVC 14.44.35207 (Build Tools 2022 17.14.47), SDK 10.0.22621.0, Node ya existente, Git y las fuentes fijadas. No hace falta WiX para la carpeta portable.

La copia fuente aprobada está en C:\proyectos\vectorcraft-paper-v027; la caché en C:\proyectos\vectorcraft-local-build; las fuentes en C:\proyectos\craft-fonts-v027.

Para reconstruir EXACTAMENTE el código aprobado, usar un checkout separado de la etiqueta; no desplazar una rama que tenga trabajo pendiente. El script congelado y corregido del build original y del empaquetado se conservan en el respaldo privado. Los scripts acumulativos mantenidos están en tools/windows/approved-base.

Comprobación sin compilar:

~~~bat
cd /d C:\proyectos\vectorcraft-paper-v027
node tools\windows\approved-base\verify-base.cjs
~~~

Compilación futura, solo cuando se necesite, reutilizando caché:

~~~bat
tools\windows\approved-base\build.cmd
~~~

Emplea release, símbolos debug desactivados, CRT estático, dos trabajos y --locked; guarda un recibo ligado a los SHA-256 de los binarios. No borra la caché. No abre la aplicación ni envía impresiones. Una compilación no equivale a una validación de impresión.

Empaquetado futuro en UNA CARPETA NUEVA:

~~~bat
tools\windows\approved-base\package.cmd C:\proyectos\VectorCraft-candidato-REVISION-UNICA
~~~

El empaquetador se niega a sobrescribir una carpeta existente, comprueba los binarios contra el recibo, sus cabeceras x64 y la identidad de fuentes GUI/CLI. Busca tanto el formato antiguo como el nuevo de carpetas de Cargo; no fija un hash interno de build. Incluye fuentes, licencias, portable.txt, BUILD-INFO.txt, CHANGES.txt y SHA256SUMS.txt. Nunca copia VectorCraftData a un portable de distribución.

Cada candidato permanece sin aprobar hasta que el operador confirme su funcionamiento. Las fechas/rutas/herramientas pueden cambiar los bytes de un nuevo build: los hashes originales identifican el portable conservado, no prometen compilaciones idénticas bit a bit.

## Cambios acumulativos

1. Leer rama, HEAD, estado, Cargo.lock, todas las revisiones y este contrato antes de editar.
2. Crear una rama experimental DESDE stable/windows-riso-v0.27.0 actual. Para cambios compartidos, partir de stable/custom-paper-v0.27.0 actual. Nunca volver a afcec8a u otra rama anterior para iniciar una mejora.
3. Hacer un cambio revisable por vez. No sustituir archivos enteros por copias originales. Guardar cambios visuales y funcionales en commits distintos.
4. Registrar el candidato en Git antes de compilar. El preflight rechaza un checkout sucio o una aplicación que no desciende de la base aprobada.
5. Si cambia craft-libs, actualizar TODOS los pins y Cargo.lock juntos; indicar VC_CANDIDATE_LIBRARY con el SHA nuevo y VC_LIBRARY_DIR con su checkout limpio. Debe descender de la revisión aprobada. No se aprueba automáticamente por compilar.
6. Ejecutar las regresiones de papel/PrintTicket y la conversión GDI antes de promover; conservar las pruebas existentes. Las 35 pruebas sintéticas pasaron en https://github.com/brazaletesexiven-dotcom/vectorcraft/actions/runs/51357233208. Usar las mismas selecciones sin ejecutar pruebas que impriman en una cola instalada.
7. Comprobar GUI, papel, orientación, escala, preferencias y copias según el alcance del cambio. Las pruebas físicas las autoriza y realiza el operador; nunca se reenvía automáticamente un trabajo de resultado desconocido.
8. Solo después de aprobación explícita: avanzar las ramas estables por fast-forward, crear otra etiqueta, actualizar contrato/defaults CI con las revisiones aprobadas y respaldar el portable. Conservar la etiqueta y el portable anteriores.

## GitHub Actions

El workflow de empaquetado vive en codex/riso-ci-v027; sus cambios CI se registran separados de las herramientas/documentación. Debe resolver la rama estable por defecto, fijar el SHA que va a usar, rechazar candidatos anteriores a la base estable, comprobar un único pin coherente de craft-libs y que su historia conserve la revisión aprobada, y ejecutar las regresiones antes de subir artefactos. Debe registrar SHA de aplicación/biblioteca/fuentes, cambios, fecha y pruebas; el ZIP contiene además hashes de ambos ejecutables. Los workflows heredados innecesarios permanecen deshabilitados. No usar certificados privados.

Una comprobación de ascendencia evita arrancar accidentalmente de una rama anterior; no demuestra que nadie haya revertido manualmente una función. Eso lo cubren revisión, regresiones y aprobación del operador.

## Respaldo privado y restauración

El portable funcional y VectorCraftData se respaldan íntegramente FUERA del repositorio, con inventario SHA-256 de todos los archivos. No subir ese inventario privado, perfiles, registros, documentos, instaladores ni cachés a GitHub. El respaldo incluye archivos fuente de los tres repositorios fijados, scripts originales corregidos, recibo, registros locales y referencias Git. Los ZIP de fuentes son snapshots; no son bundles del historial completo.

Para restaurar, extraer/copiar el respaldo a OTRA carpeta y verificar su inventario. No sobrescribir el portable funcional. No limpiar la caché para restaurar una versión: mantenerla y reutilizarla cuando la configuración sea compatible.

## Flujo principal local

El operador confirmó que el desarrollo y despliegue deben continuar principalmente en su PC. No hace falta GitHub para editar, compilar, probar ni ejecutar. Los workflows se revisaron y sus cambios quedaron registrados por separado, pero la validación nueva en runner no se ejecutó al priorizar el flujo local. No declarar probado ese CI nuevo hasta ejecutarlo con autorización.

Abrir este checkout estable como proyecto de trabajo. No usar por accidente C:\proyectos\vectorcraft (la copia anterior, conservada intacta). GitHub no es un requisito para las próximas modificaciones locales.
