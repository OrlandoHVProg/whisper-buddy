# PDF en entrevistas · prueba local en macOS

[English](pdf-retrieval.en.md) · 2026-12-13 · Apple Silicon · 0.1.50

## Búsqueda entre idiomas en `271207b`

En los dos últimos exámenes ciegos con PDF de texto, la búsqueda acertó **9/10 y 7/10**. Con `f438384` se obtuvieron 8/20 en los mismos casos. En 8/10 comparaciones se recuperaron todos los fragmentos exigidos, cada uno en su archivo y página física. Con los tres primeros pasajes habrían sido 5/10. En 8/10 consultas sin respuesta no se devolvió ningún pasaje. Otro control con diez preguntas que sí tenían respuesta dio 8/10. Esta prueba local no usó Gemini.

| Formato | Comparaciones completas | Ausencias sin pasajes |
| --- | ---: | ---: |
| Texto | 8/10 | 8/10 |
| Dos columnas | 8/10 | 8/10 |
| Imagen | 6/10 | 8/10 |
| Imagen y pie digital | 7/10 | 8/10 |

Los dos últimos exámenes (cc y dd) reutilizaron los archivos de 4 y f, sorteados antes de redactar las preguntas. Comprobamos que no había duplicados literales. Se puntuó el ejecutable final una sola vez en ese par. Hubo 20 rondas con distintas revisiones y se detuvo la prueba en la primera que logró 8/10 en cada categoría. Una de las dos tandas quedó por debajo de ocho. Cada examen combinó cinco comparaciones entre idiomas y cinco datos ausentes. Revisores independientes prepararon documentos ficticios y preguntas sin ver la implementación ni pruebas anteriores. Los archivos y el ejecutable quedaron fijados antes de puntuar. Las consultas escritas y las intervenciones seleccionadas dieron los mismos totales. No se cuentan dos veces ni los turnos repetidos ni los formatos. En las 20 consultas escritas sobre texto la mediana fue de 57,9 ms y el máximo de 1984,4 ms. Se incluye el primer uso en un proceso nuevo de prueba por examen. Se excluyen la importación, la generación y la interfaz.

**Alcance del resultado.** Se probaron varias revisiones consecutivas. Los [primeros intentos](../src-tauri/tests/fixtures/pdf-interview/multilingual/first-pass.csv) sumaron 255/400 entre versiones. Al repetir [todos los casos](../src-tauri/tests/fixtures/pdf-interview/multilingual/README.md) con el código final se acertaron 149/200 comparaciones y 138/200 ausencias. Con `f438384` fueron 84/200 y 76/200. En total, la revisión final acertó 287/400 (71,75 %) frente a 160/400 de la inicial. Con los tres primeros pasajes recuperó 130/200 comparaciones completas. El último par por sí solo no demuestra un 80 % sostenido. En los 140 casos de texto anteriores, la recuperación completa bajó de 95 a 87 de 98 preguntas con respuesta, incluidas las comparaciones, que pasaron de 52 a 48 de 55. Las ausencias correctas pasaron de 40 a 38 de 42.

Entrevista ordena los pasajes autorizados con un modelo multilingüe incluido en la app. Si no carga, sigue buscando por palabras. Una comparación puede añadir dos extractos con un máximo total de 4.200 caracteres. Las consultas directas comprueban si la fuente contiene el valor solicitado. Aún se puede perder un matiz al cambiar de idioma o recuperar un dato que corresponde a otra cosa. [Arquitectura](ARCHITECTURE.md).

## Comparaciones y datos ausentes en `f438384`

En el **control ciego de `f438384`** se acertaron 5 de 10 búsquedas frente a 1 de 10 con `b340614`. La prueba usó diez preguntas nuevas sobre documentos ya conocidos, con el ejecutable congelado antes de leerlas. Se recuperaron todos los pasajes necesarios en 2 de 5 comparaciones. En 3 de 5 preguntas sin respuesta la búsqueda no devolvió pasajes. Son resultados de recuperación local. Gemini Flash devolvió HTTP 429 al pedirle que respondiera con citas, así que no hay una medición de precisión ni de tiempo de respuesta del modelo.

Se añadieron 74 preguntas a las 66 de la prueba anterior. El total combina casos de ajuste y controles. Cada caso se ejecutó por escrito y como intervención seleccionada en cuatro formatos, con los mismos documentos para cada versión. Ambos modos dieron los mismos aciertos. La tabla muestra tiempos de búsqueda manual en milisegundos, sin importación, red, generación ni interfaz.

| Formato | Comparaciones completas antes → ahora | Todas las preguntas con evidencia antes → ahora | Ausencias sin pasajes antes → ahora | Mediana y p95 actuales |
| --- | ---: | ---: | ---: | ---: |
| Texto | 40 → 52 de 55 | 81 → 95 de 98 | 9 → 40 de 42 | 13,90 y 23,30 |
| Dos columnas | 40 → 52 de 55 | 81 → 95 de 98 | 9 → 40 de 42 | 14,23 y 26,79 |
| Imagen | 37 → 48 de 55 | 78 → 91 de 98 | 9 → 40 de 42 | 14,13 y 24,99 |
| Imagen con pie digital | 37 → 48 de 55 | 78 → 91 de 98 | 9 → 40 de 42 | 14,36 y 22,36 |

**Qué cambió.** En Entrevista se priorizan documentos distintos antes de escoger hasta tres páginas autorizadas. Se comprueba la relación entre entidad, cantidad, unidad y evento en consultas específicas. Los recortes intentan terminar la frase. Al cambiar de tema se evita reutilizar la propuesta y las páginas de la pregunta anterior. Si falta respaldo para una consulta documental reconocida y no hay otra fuente pertinente, la app puede indicar la limitación en local. En Auto queda sin respuesta. Si solo existe una parte del contraste, se pide al modelo que cite por separado lo sustentado e identifique la parte desconocida.

**Qué generaliza.** Las 74 preguntas añadidas pasaron de 27/41 a 38/41 comparaciones completas con texto y de 2/33 a 31/33 ausencias sin pasajes. Esas cifras incluyen preguntas usadas para ajustar el código. Los primeros intentos con `reserve`, `final`, `confirm` y `exam` dieron respectivamente 9/12, 7/10, 6/10 y 5/10 al sumar los dos criterios. Los tres primeros se usaron después para corregir fallos. El último quedó intacto. En ese control, E01 necesitaba dos páginas del CV además de la oferta. E04 y E05 perdieron evidencia al relacionar preguntas con pasajes en otro idioma. E08 y E09 recuperaron material relacionado que no identificaba los idiomas ni el programa solicitado. Un pasaje relacionado no demuestra que el modelo inventaría la respuesta. En escaneos también fallaron cuatro referencias literales por diferencias de OCR.

**Comprobación en la app.** En `d86ed2c`, dos preguntas sin respaldo se resolvieron localmente en 6 y 8 ms en español e inglés. Al reabrir la reunión se conservaron los mensajes sin citas. En `f438384` una tercera se resolvió localmente en 6 ms. Las tres consultas de comparación a Gemini, incluida una con tres documentos, devolvieron HTTP 429. Se usaron exclusivamente reuniones ficticias sin grabación. Los rechazos del proveedor y los avisos locales se excluyen de cualquier puntuación de Gemini.

[Resultados agregados](../src-tauri/tests/fixtures/pdf-interview/comparisons.csv) · [Mediciones individuales](../src-tauri/tests/fixtures/pdf-interview/comparisons-cases.csv) · [Reproducción](../src-tauri/tests/fixtures/pdf-interview/README.md)

## Prueba anterior de extracción y OCR en `b340614`

Con la pregunta escrita, la aplicación recuperó **toda la evidencia prevista en 54 de 57 casos con texto y en 52 de 57 con escaneos**. En el control independiente de 14 preguntas fueron 12 y 11, respectivamente. Son resultados de extracción y búsqueda. La prueba termina antes de generar una respuesta.

## Qué se comprobó

Tres escenarios sintéticos contienen CV, ofertas y guías de preparación. El segundo añade una oferta de otra empresa. Se prepararon diez documentos de dos páginas y 66 preguntas en inglés y español. De ellas, 57 tenían respuesta, 14 exigían contrastar dos páginas y 9 pedían datos ausentes. Los cuatro formatos reutilizan las mismas preguntas. No se usaron CV personales, bases de reuniones reales ni servicios de IA.

Cada párrafo esperado tiene una cadena de referencia. Para puntuar, la cadena debe estar en el fragmento recuperado del documento y la página física correctos. Se ignoran diferencias de mayúsculas, acentos y espacios. Las cifras y la puntuación se conservan. Por ejemplo, devolver solo la página correcta, con la respuesta fuera del extracto, cuenta como fallo. Una errata del OCR también puede hacer fallar una coincidencia. El criterio no mide si todo el resto del fragmento es pertinente.

| Formato de origen | Manual anterior | Manual actual | Turno anterior | Turno actual | Mediana y p95 actuales en manual |
| --- | ---: | ---: | ---: | ---: | ---: |
| Texto seleccionable | 30/57 | 54/57 | 31/57 | 54/57 | 8,90 y 13,93 ms |
| Dos columnas de texto | 30/57 | 54/57 | 31/57 | 54/57 | 8,84 y 13,83 ms |
| Imagen sin texto | 9/57 | 52/57 | 9/57 | 52/57 | 8,64 y 14,05 ms |
| Escaneo con pie de página seleccionable | 0/57 | 52/57 | 0/57 | 52/57 | 8,62 y 13,86 ms |

En texto, los aciertos por tema fueron 16/16 en CV, 13/14 en preparación, 12/13 en oferta y 13/14 en contraste. En imagen el contraste bajó a 11/14. En dos columnas se usó un orden de escritura por columna. No se comprobó la reconstrucción de tablas ni de líneas intercaladas por un maquetador.

Con 9 preguntas sin respuesta, la búsqueda actual no devolvió pasajes en 7 y devolvió material relacionado en 2. Esos dos casos preguntaban por la duración del contrato y la fecha exacta de una actuación. Un pasaje relacionado no acredita esos datos. Antes, los nueve escaneos con pie parecían vacíos incluso en los casos con respuesta porque se perdía el cuerpo.

## Lectura, búsqueda y respuesta

- **Lectura.** Se usa la integración nativa con PDFKit y Vision. En los escaneos se localizaron 69 de 71 referencias en el texto extraído, frente a 25 en la versión anterior. Si hay hasta cuatro líneas de texto breve en los márgenes y contenido visible en el centro, se enmascaran los márgenes digitales antes del OCR del cuerpo. El renderizado de PDF limita el lado mayor a 1.350 píxeles. La importación mediana por PDF escaneado de dos páginas pasó de 824 a 931 ms en esta ejecución.
- **Búsqueda.** El perfil Entrevista filtra documentos por sesión y permiso antes de consultar hasta 20 páginas candidatas. Se priorizan grupos cercanos de términos, sinónimos bilingües y términos poco repetidos. Se entregan como máximo tres fragmentos. Las preguntas de presentación pueden tomar el inicio del CV identificado. Al preguntar por datos concretos como sueldos y fechas, se comprueban señales del atributo y, cuando se detecta, el nombre compuesto de la entidad. Las abreviaturas, nombres mal transcritos y varias ofertas en un documento pueden resultar ambiguos.
- **Respuesta.** Se probaron las instrucciones y la selección de contexto para que Gemini distinga el CV de las sugerencias de práctica y de los requisitos de la empresa. Se mantuvo la consulta local y se verificó la revocación del permiso por sesión. El permiso permite enviar texto, nombre de archivo sin la ruta y número de página. Conviene usar nombres de archivo sin información personal y revisar la página original. La prueba no mide la interpretación del modelo, el reconocimiento de voz ni la latencia de extremo a extremo.

## Cómo interpretar las cifras

Se comparó el código de `2a92612` con `b340614` usando el mismo banco de pruebas. Los dos primeros conjuntos se usaron para ajustar la recuperación. El tercero, `check`, quedó reservado hasta congelar el ejecutable. Con texto, el resultado de ese control pasó de 7/14 a 12/14. Con imagen pasó de 1/14 a 11/14. La muestra es pequeña y los documentos son sintéticos.

Se midió `retrieve_with_focus` en el binario de pruebas de Rust, con SQLite en memoria y acceso de nube simulado mediante permisos locales, sin conectarse a ningún proveedor. Cada consulta se ensayó por escrito y como única intervención seleccionada. No había otras fuentes. Se excluyeron importación, generación y pantalla. La búsqueda adicional tiene un coste. Con texto, la mediana anterior fue de 2,46 ms.

[Resultados agregados](../src-tauri/tests/fixtures/pdf-interview/results.csv) · [Mediciones individuales](../src-tauri/tests/fixtures/pdf-interview/cases.csv) · [Reproducción local](../src-tauri/tests/fixtures/pdf-interview/README.md)

Para recuperar contenido que antes se perdía en escaneos ya guardados, vuelve a importar el PDF original. El cambio no reconstruye páginas a partir de una extracción antigua ni modifica las citas guardadas.
