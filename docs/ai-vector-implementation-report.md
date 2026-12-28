# Informe de integración de IA — código pendiente de compilar

## Estado de las fases

La auditoría y la implementación inicial de las fases 1–6 están escritas en la rama local experiment/print-dialog-fixed-layout, sobre VectorCraft 0.27.0. No se ejecutó una compilación, pruebas Rust, una generación real ni la interfaz nueva. La fase 7 requiere autorización expresa. Este informe describe el código preparado, no certifica su funcionamiento.

La biblioteca compartida está fijada a 6c830ea780615fae963a4969cd657ae4f433fa63, descendiente de la base aprobada de impresión. Esa revisión solo está guardada localmente; no se publicaron cambios ni se ejecutó GitHub Actions. La aplicación mantiene cambios pendientes de registrar, incluidos los iconos previamente aprobados. No se cambió la rama.

## Funciones preparadas

- Panel nativo Artificial Intelligence desde el menú Window, con Text to vector e Image to vector. Usa los controles, colores, navegación y representación de imágenes del proyecto. Su presentación, foco, accesibilidad y traducciones requieren revisión cuando se autorice compilar; las claves de traducción nuevas son inglesas conforme a las reglas del proyecto.
- Generación desde instrucciones, con tipo de gráfico, detalle, color, ancho de trazo solicitado, degradados, fondo, propuestas y calidad. Las opciones creativas se convierten en instrucciones; no se envían como parámetros inventados del proveedor.
- Imagen seleccionada o carga local PNG/JPEG/WebP, con trazado convencional o reconstrucción mediante OpenAI. Se reutiliza Image Trace. La fuente no se reemplaza; los resultados se guardan temporalmente hasta Insert in document.
- Dos rutas explícitas: SVG directo y PNG más trazado local. Las propuestas se solicitan secuencialmente, hasta cuatro, con n=1. No hay reintentos automáticos ni conversión de un rechazo SVG en otra petición de pago.
- Trabajo en segundo plano, progreso, cancelación y bloqueo de reemplazo mientras un trabajador cancelado no haya terminado. Cancelar descarta el resultado; no garantiza que una petición ya recibida por OpenAI deje de facturarse.
- Vista previa de las propuestas mediante el renderizador existente e inserción en el centro de la mesa activa, conservando proporciones y el portapapeles interno. Reutiliza place_clip y el historial para una operación deshacible. Rechaza un resultado sustituido, otro documento o una imagen fuente modificada.
- Preferencias Artificial Intelligence > OpenAI: modelo predeterminado, campo de clave oculto, guardar/eliminar/reemplazar y verificación explícita. La clave no forma parte de preferencias serializadas, documentos ni parámetros de comandos. Credential Manager en Windows usa una entrada propia; si guardar falla, queda solo en memoria y se informa. Una eliminación fallida bloquea la reutilización silenciosa de la clave en esa sesión y avisa de que puede seguir almacenada.
- Verificación de conexión mediante GET /v1/models, sin generar imágenes. Filtra los modelos documentados por los listados por la cuenta. Esto no certifica acceso SVG.
- Registro temporal del consumo que devuelve la API, también si después falla la validación o se descarta el resultado. No se inventan precios ni estimaciones de coste.

## Contrato oficial

La documentación consultada describe gpt-image-2.6-flare y gpt-image-2.6-sunburst con salida SVG condicionada al acceso del proyecto. Se usan POST /v1/images/generations y POST /v1/images/edits. En SVG se omiten streaming, imágenes parciales, compresión y parámetros de fondo raster. Las ediciones llevan bytes raster como data URL y store:false. La selección opcional del autor SVG no se envía porque su habilitación no se ha comprobado.

También se listan gpt-image-2.5-flare y gpt-image-2.5-sunburst para la ruta PNG; el código rechaza utilizarlos con SVG directo. Ninguna compatibilidad de una cuenta real está comprobada. Fuente: https://developers.openai.com/api/docs/guides/image-generation .

## Validación de vectores y perfil monocromático

El contenido se analiza con craft-xml en modo estricto y límites de tamaño, profundidad, elementos y atributos. Se rechazan DTD, scripts, eventos, imágenes, referencias externas, CSS no admitido, filtros y animaciones. Se reescribe el árbol admitido y se importa con vectorcraft-svg sin lector de archivos. Se comprueban objetos editables, dimensiones, coordenadas, número de nodos y anclas. Una extensión SVG o una respuesta HTTP correcta no bastan para considerar válido un resultado.

El perfil Monochrome printing solicita tinta negra sólida y contornos claros. Comprueba pinturas negras/blancas sólidas, ausencia de degradados, opacidades y anchos de trazos explícitos. No mide el espesor de todas las formas rellenas, no convierte automáticamente a tinta K exclusiva, ni certifica escala física, resolución o resultado del controlador. No cambia la impresora ni el diálogo de impresión.

## Archivos principales

| Área | Archivos y funciones |
|---|---|
| Cliente oficial reutilizable | craft-libs: crates/ai-images/Cargo.toml y src/lib.rs; request_body, parse_output, ImageTransport, OpenAiImages |
| Configuración y prompts | crates/engine/src/ai_vector/options.rs; Options::check, instructions, request |
| Credenciales | crates/engine/src/ai_vector/credentials.rs; Credentials, CredentialBackend y almacén nativo |
| Generación y trazado | crates/engine/src/ai_vector/mod.rs; Generator, OpenAiGenerator, trace_svg, faithful y métodos Session::ai_* |
| Trabajo y resultados | crates/engine/src/ai_vector/runtime.rs; State::start, poll, cancel, snapshot |
| Validación SVG | crates/engine/src/ai_vector/svg.rs; validate y Report |
| Comandos | crates/engine/src/cmd/aivector.rs; aiVector.generate, results, verify, cancel, insert; registro en cmd.rs |
| Estado del motor | crates/engine/src/lib.rs y session/documents.rs |
| Preferencia no secreta | crates/engine/src/prefs.rs y cmd/prefscmds.rs; aiOpenaiModel |
| Panel | crates/ui-egui/src/panels/ai_vector.rs; show y credentials; integrado en panels.rs, state.rs, app.rs, lib.rs y menus/tree.rs |
| Página de preferencias | crates/ui-egui/src/prefs_dialog/{model,placement}.rs |
| Reutilización sin cambiar comportamiento | Visibilidad interna de conceptvector::source y dialogs/import_pdf::render_preview |
| Dependencias | Cargo.toml, Cargo.lock, apps/vectorcraft-web/Cargo.toml y crates/engine/Cargo.toml |
| Pruebas y procedencia | ai_vector/tests.rs, tests en svg.rs y craft-ai-images; ASSETS.md, craft-libs/ATTRIBUTION.md y notas de progreso |

## Dependencias

Se añaden dos paquetes compartidos: craft-ai-images y craft-ai-core, con la misma revisión inmutable que el resto de craft-libs. Se reutilizan ureq, serde, serde_json y chrono ya presentes en el archivo de dependencias. No se añadió ninguna versión de paquete externo ni se retiraron paquetes existentes. Las licencias de los componentes compartidos son MIT OR Apache-2.0; las bibliotecas existentes mantienen sus licencias y avisos. No se incorporó VTracer, Python, Node para el usuario final ni un motor de modelos locales. La evaluación de VTracer se limitó a su descripción pública y licencia MIT: https://github.com/visioncortex/vtracer .

## Pruebas preparadas, no ejecutadas

Nueve pruebas cubren construcción de solicitudes SVG y ediciones JSON, rechazo de resultados URL/formato erróneo, credenciales simuladas y fallo del almacén, cancelación sin reintentos ni fallback, consumo recibido antes de descartar, respuestas tardías, inserción con deshacer/rehacer y portapapeles conservado, trazado monocromático y validación de contenido SVG inseguro. Los SVG, píxeles y credenciales son sintéticos y están atribuidos. No se contacta con la API ni con el almacén real en esas pruebas.

Se mantienen las pruebas anteriores de impresión, campos del diálogo, geometría del cuadro e iconos. No se desactivó ni se debilitó ninguna prueba.

## Verificaciones realizadas sin compilar

- Formateo del código Rust y lectura de manifiestos mediante cargo metadata --offline --locked --no-deps.
- Resolución de dependencias y comparación de Cargo.lock: solo dos paquetes internos añadidos; versiones externas conservadas.
- Comparación del backend Windows/DEVMODE/papel con la base RISO: sin cambios.
- Comparación del diálogo con la revisión del diseño anterior a IA: sin cambios.
- Comparación de 30 SVG y tres archivos principales de integración de iconos con el respaldo previo a IA: contenido conservado.
- SHA-256 de los ejecutables del portátil funcional: iguales a los registrados en la base aprobada. Sus carpetas de datos y respaldo no se copiaron ni se modificaron.
- No se observaron procesos rustc.exe ni link.exe durante la revisión final. No se generó un ejecutable nuevo.

## Límites y trabajo pendiente

La integración es experimental y no compilada: pueden quedar errores de tipos, de integración, de accesibilidad o de comportamiento que solo detecten las pruebas y la aplicación. El validador admite un subconjunto conservador de SVG; un SVG válido con funciones no admitidas se rechazará y no se insertará parcialmente como éxito. La ruta PNG traza colores y curvas, no conserva automáticamente texto como tipografía editable ni garantiza fidelidad exacta. Eliminar fondo en trazado trata blanco/transparencia; no es segmentación semántica universal. Las instrucciones de grosor en contenido relleno, la reconstrucción de texto y las demás indicaciones generativas no son garantías técnicas.

La nueva ruta de IA está preparada para escritorio; en WASM se informa de que no está disponible y se conserva el panel offline existente. Los comandos asíncronos requieren una sesión persistente para consultar el resultado; no se ejecutan desde scripts, repeticiones ni lotes transaccionales. La clave se configura desde la interfaz o el adaptador seguro del anfitrión, nunca como parámetro registrado que pueda entrar en un historial.

Para la fase 7 faltan: registrar el candidato de la aplicación, ejecutar formato/lint/pruebas con mocks y regresiones de impresión, compilar GUI/CLI con el entorno ya instalado, generar un portátil en otra carpeta y comprobar interfaz/teclado/árbol de accesibilidad. Cualquier prueba de pago con OpenAI o impresión física exige autorización separada. Las ramas estables no se promueven por el hecho de compilar.
