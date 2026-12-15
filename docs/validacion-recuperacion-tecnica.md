# Recuperación de código y notas en preguntas técnicas

Validación local del 2026-12-15 sobre la [revisión 42](validacion-ingenieria-revision-42.md) de WhisperBuddy 0.1.67. La comparación parte de `889003c`. La configuración de generación y los ejemplos congelados siguen iguales.

## Qué fallaba

La app perdía 35 referencias antes de construir la petición. En las 22 preguntas afectadas faltaban 18 fragmentos de código y 17 de Markdown. En siete preguntas estaba el archivo de código esperado pero faltaba parte del comportamiento. Dos preguntas necesitaban recuperar tanto código como notas.

Un acierto requiere la ruta relativa correcta y el texto literal dentro de una misma fuente. Una mención en la pregunta, una etiqueta, un cálculo o una pista del sistema no cuentan. La referencia se comprueba al buscar, al seleccionar y al serializar.

| Serie y caso | Evidencia ausente en la base | Fragmentos |
| --- | --- | ---: |
| blind V02 | Copia del estado antes de modificar la capa | 1 |
| crosscheck L01 | Tamaño del cuadro, exenciones y emparejamiento | 3 |
| crosscheck L09 | Condiciones vigentes frente a la propuesta de suplencias | 1 |
| fresh J08 | Comprobación de inicio y destino del trayecto | 2 |
| fresh L03 | Lectura y ampliación de un préstamo | 2 |
| fresh R04 | Expansión recursiva de dependencias | 1 |
| independent A04 | Guardado de la opción antes de restaurarla | 1 |
| independent A10 | Condición de publicación para admitir otra respuesta | 1 |
| jade T10 | Inicialización entre la firma y el bucle | 1 |
| reserve A02 | Comparador pasado a la ordenación | 2 |
| reserve A03 | Construcción y consulta del conjunto de secuencias | 2 |
| reserve A05 | Regla sobre el tiempo de interrupción | 1 |
| reserve A10 | Orden de salida y tratamiento de los cabezas de serie | 2 |
| reserve B05 | Extremos del intervalo y decisión sobre el ataque compartido | 3 |
| reserve B09 | Redondeo a la rejilla y estado de la propuesta de desempate | 3 |
| reserve C02 | Filtro de vigencia de las hojas | 1 |
| reserve C03 | Construcción de la clave de tesela | 1 |
| summit E03 | Niveles absolutos y actualizaciones sucesivas | 2 |
| summit I03 | Ancho de corte con sangrado a ambos lados | 1 |
| transfer A04 | Restricciones de empaquetado por ruta | 2 |
| transfer B05 | Unión del patrón reflejado | 1 |
| transfer C10 | Propuesta de adelantar una pista | 1 |

## Qué cambió

- **Código.** Una segunda búsqueda comprueba si un tipo tiene un consumidor, si hay una función citada por la operación principal o si se omitió un fragmento entre dos pasajes. Para archivos breves combina el vocabulario de la declaración y el cuerpo. Cada cita sigue apuntando a su propio intervalo.
- **Idiomas.** Se separan identificadores compuestos y se agrupan flexiones. Un concepto puede corresponder a varias traducciones y se cuenta una vez por archivo. El [generador reproducible](../scripts/build-bilingual-terms.py) usa dos archivos públicos con sumas SHA-256 fijadas. Produce 64.805 pares, sin leer las pruebas. [Procedencia y atribución](licenses/NOTICE-WordNet.txt).
- **Selección.** Una solicitud de normas puede conservar una nota que coincide en otro idioma. Una operación identificada y respaldada por una norma relacionada limita la ampliación. El estado de una propuesta sigue separado del de una decisión.
- **Límites.** Se conserva el plazo total de 400 ms de la búsqueda manual. Si la ampliación falla o llega tarde se conservan los resultados iniciales. Por tipo de fuente se usa el índice acotado o una consulta FTS5 de hasta 48 candidatos. Las palabras de búsqueda no autorizan rutas. Se vuelven a verificar permisos, revisión y archivo antes de aceptar un resultado.
- **Desempates.** El identificador de un fragmento depende de la autorización del índice. Ahora el orden de los empates usa la ruta y la posición del pasaje. Al reconstruir los índices ya no se usa un identificador aleatorio para elegir entre dos fragmentos equivalentes.
- **Espacio.** Entran como máximo una ampliación de Git y una de notas dentro de las ocho fuentes. Si no queda sitio, se busca primero un resultado que el selector iba a descartar. Una implementación bien respaldada también puede sustituir una nota opcional sin coincidencia literal posterior a los cinco primeros resultados.

## Comprobaciones

| Medida | Base | Con el cambio |
| --- | ---: | ---: |
| Preguntas con todas sus referencias | 788/810 | 810/810 |
| Referencias recuperadas | 2.431/2.466 | 2.466/2.466 |
| Referencias seleccionadas | 2.431/2.466 | 2.466/2.466 |
| Referencias en la petición | 2.431/2.466 | 2.466/2.466 |
| Referencias anteriores perdidas | — | 0 |
| Preguntas dirigidas al tipo de respuesta incorrecto | 0 | 0 |
| Preguntas completas en las cuatro primeras fuentes | 776/810 | 785/810 |
| Primera fuente con alguna referencia esperada | 789/810 | 792/810 |
| Mediana de bytes del contexto | 843,5 | 908 |
| Control adicional de 15 pares bilingües | 15/30 | 30/30 |
| Referencias del control adicional | 60/75 | 75/75 |

El contexto mediano creció un 7,6 %. Hay 20 indicaciones de normas y cinco de propuestas que apuntan fuera de los archivos exigidos por la rúbrica, tantas como antes. Son candidatas para revisión, no una calificación de la respuesta. Ninguna referencia que antes llegaba se perdió. El pase con reapertura comprobó los 2.901 extractos seleccionados y también los candidatos descartados antes de enviar.

El [control adicional](../src-tauri/tests/fixtures/technical-qa/diagnose_retrieval.py) se preparó y ejecutó en la base antes de cambiar el buscador. Usa tres dominios y plantillas con 15 pares de preguntas. En cada pareja se pregunta por la ejecución y por una regla en otro idioma. El conjunto prueba los mecanismos en aislamiento. No equivale a una evaluación ciega de 30 problemas de ingeniería independientes.

### Repetición con índices nuevos

Las tres pasadas de la versión final devolvieron las 2.466 referencias. En la primera, con la reapertura de citas activada, una petición incluyó tres pasajes secundarios menos que en las otras dos. En esa pregunta de exportación SVG coincidieron el código, la norma y sus posiciones. Las dos últimas pasadas completas produjeron peticiones idénticas para los 810 casos. Otras dos repeticiones de las 30 preguntas de esa serie reprodujeron el mismo resultado. Sigue siendo posible recibir menos contexto opcional si se agota el plazo.

### Controles complementarios

Pasaron 578 pruebas de la biblioteca de Rust y 20 de Python. El control de objetivos comprobó 180 peticiones simuladas en dos configuraciones de Flash-Lite. Las pruebas adicionales cubren notas sin permiso para la nube, permisos de otra reunión, cambios en disco, tiempo agotado, desempates e índices grandes. Se compiló la aplicación de macOS, se verificó la firma local y se comparó el aviso del diccionario incluido en el paquete con el original del repositorio.

## Reproducción sin red

Desde el entorno de desarrollo de macOS, con las dependencias disponibles localmente, ejecutar los controles de forma secuencial. El segundo crea una serie sintética temporal.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
export WB_TECHNICAL_MODEL=gemini-3.5-flash-lite
export WB_VERIFY_SYNTHETIC_CITATIONS=1
python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --require-complete --repeat
python3 -B src-tauri/tests/fixtures/technical-qa/diagnose_retrieval.py
python3 -B src-tauri/tests/fixtures/technical-qa/diagnose_objectives.py --check
(cd src-tauri && cargo test --locked --offline --tests)
(cd src-tauri && cargo test --locked --offline --lib offline_technical_ -- --ignored --test-threads=1)
```

El control estricto conserva las máscaras históricas y también falla ante cualquier referencia incompleta. El modo de comprobación de citas vuelve a abrir los resultados y verifica archivo, texto y líneas. La evaluación termina en la petición preparada. La corrección de las respuestas de Gemini, la pertinencia de las citas que elija y el objetivo de cinco segundos requieren el [ensayo con el proveedor](validacion-ingenieria-revision-42.md).
