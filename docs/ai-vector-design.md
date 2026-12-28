# Integración de IA: auditoría y diseño previo

Estado: implementación por fases, sin compilar ni llamar a la API. Se conserva 0.27.0 en la rama experimental actual, con los cambios del diálogo y los iconos aprobados. El portable funcional queda fuera del trabajo.

## Evidencia del proyecto

- crates/engine registra comandos; Session::edit y el portapapeles interno gestionan inserción, selección y deshacer/rehacer. Los comandos del registro son accesibles por CLI/MCP; no se altera su confinamiento de archivos.
- crates/svg importa geometría editable mediante usvg y ofrece ImportOptions sin lector de archivos. El importador general también admite imágenes y vínculos: el resultado de IA necesita una validación adicional estricta antes de utilizarlo.
- crates/trace ya implementa cuantización, ruido, curvas Bézier, trazos, paletas, transparencia y cancelación. No hace falta añadir VTracer ni instalar Python/Node para el usuario final. VTracer declara MIT; se evaluó su descripción, no se importa su código.
- crates/engine/src/concept_vector.rs y cmd/conceptvector.rs ya tienen proveedores locales, límites de geometría, trabajos temporales e inserción deshacible sin modificar la imagen fuente. panels/concept_vector.rs tiene ejecución en segundo plano y comparación. No se reemplazan.
- craft-ai-core ya proporciona SecretString, tipos de trabajo y utilidades de payload; craft-ai tiene HTTP mediante ureq para texto. El adaptador oficial de imágenes se incorpora como craft-ai-images, independiente del adaptador de chat y sin cargar detección de hardware o descarga de modelos locales.
- El motor ya depende de keyring-core y almacenes nativos, incluido Credential Manager en Windows. Las credenciales de OpenAI usarán entradas propias; nunca las entradas de recuperación ni los documentos.
- La arquitectura egui y los controles del proyecto se reutilizan. El panel de IA no añade una interfaz web ni automatiza otra aplicación.

## Contrato oficial revisado

Fuente: https://developers.openai.com/api/docs/guides/image-generation (consultada durante esta auditoría).

La guía documenta gpt-image-2.6-flare y gpt-image-2.6-sunburst y salida SVG mediante /v1/images/generations y /v1/images/edits cuando el proyecto tiene acceso. SVG requiere n=1, sin streaming, partial_images ni output_compression. La selección opcional svg.model no se enviará sin habilitación explícita. Edits acepta una imagen rasterizada, incluida la forma JSON images[].image_url con un data URL.

GET /v1/models comprueba autenticación y modelos listados, no demuestra acceso SVG. No se hará una generación para comprobar la conexión. Un rechazo SVG se mostrará; pasar a PNG más trazado requiere otra acción explícita, sin reintentar ni cobrar automáticamente. Las variantes se solicitan de una en una, con límite y cancelación entre ellas. Se conserva el consumo devuelto sin inventar un importe monetario.

## Diseño

1. Adaptador reutilizable craft-ai-images: contrato tipado, límites, errores sin texto remoto ni secretos, sin redirecciones, plazos finitos y transporte simulado para pruebas.
2. Módulo ai_vector del motor: opciones propias convertidas en prompt, proveedor sustituible, validación SVG estricta, trazado local, resultados temporales, una solicitud en curso por sesión y confirmación separada para insertar.
3. Credenciales separadas de preferencias y documentos: secreto opaco, entrada propia del almacén nativo solo si el usuario elige guardarlo; memoria temporal si no está disponible. Nada de claves en comandos registrados, registros o resultados de automatización.
4. Panel nativo Artificial Intelligence, con texto e imagen, elección de ruta explícita, opciones, aviso de envío/coste, progreso, cancelación, comparación e inserción. Configuración OpenAI con clave oculta y verificación explícita.
5. Perfil Monochrome printing: instrucciones para negro sólido y comprobaciones locales de colores, dimensiones, trazos y degradados. No promete medir el grosor de todas las formas rellenas ni modificar el controlador RISO.
6. Pruebas simuladas preparadas. Compilación, ejecución de pruebas, GUI y API real quedan pendientes de autorización.

## Límites que se comunicarán

La reconstrucción generativa puede alterar texto y geometría. Cancelar una petición ya enviada no garantiza que el servidor detenga el trabajo o deje de cobrarlo; no se iniciará otra petición hasta terminar el trabajador anterior. Se rechazarán SVG con raster, scripts, recursos externos, filtros no admitidos y geometría fuera de límites. Ningún resultado se insertará automáticamente.

## Referencias

- OpenAI: https://developers.openai.com/api/docs/guides/image-generation
- Arranque API: https://developers.openai.com/api/docs/quickstart
- VTracer (evaluación, no dependencia): https://github.com/visioncortex/vtracer
- Trabajo relacionado upstream: https://github.com/storytold/vectorcraft/issues/4596 ; no se publica ni reclama un issue para este experimento local.
