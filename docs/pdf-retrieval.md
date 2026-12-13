# PDF en entrevistas · prueba local en macOS

[English](pdf-retrieval.en.md) · 2026-12-13 · Apple Silicon · 0.1.50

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
