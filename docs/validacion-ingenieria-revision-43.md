# WhisperBuddy · Evaluación de Gemini 3.5 Flash-Lite en la revisión 43

## Protocolo del 2026-12-15

La prueba usa la rama local de 0.1.67 en macOS, con el proveedor `gemini-3.5-flash-lite`. La interfaz de ensayo envía la pregunta mediante el formulario y los comandos de la aplicación. La medición termina cuando una segunda lectura confirma que la respuesta guardada coincide con la devuelta. Incluye la búsqueda, la red, la generación, la validación y la persistencia. No incluye la transcripción del audio ni la construcción del índice de cada repositorio. Usa las rutas reales de generación y guardado, con almacenes aislados y un solo intento. Las anticipaciones de texto no cuentan como respuesta.

Cada pregunta vale un acierto si se cumplen todas las condiciones siguientes.

1. La app entrega y guarda una respuesta en menos de 5.000 ms. Se mantienen en el denominador los errores de transporte, las respuestas incompletas, los rechazos y las tardías.
2. La respuesta resuelve el encargo completo. Cuando se piden el resultado actual y el nuevo, deben figurar ambos. Se admite una solución equivalente que cumpla las restricciones. Una estimación sin observaciones debe distinguir el dato ausente del procedimiento para medirlo.
3. Los hechos relativos al código y a las reglas se apoyan en las fuentes correctas. Se comprueba cada identificador contra el archivo y sus líneas. Un nombre de archivo, una importación o una cita que corresponde a otra afirmación son insuficientes.

Se congelaron las preguntas, los archivos y las rúbricas antes de medir. Los casos estaban en español e inglés y usaban documentos y proyectos ficticios. El evaluador recibió las respuestas barajadas, con referencias, código y rúbrica. La clave de variante y los tiempos se cruzaron después de puntuar el contenido. Se usó un único revisor, que también preparó las preguntas. Esta limitación impide considerar la revisión una réplica externa independiente.

## Diagnóstico antes de la confirmación

Se siguió el [plan de la revisión 42](validacion-ingenieria-revision-42.md). El panel comparó 12 problemas de ingeniería por pares en cuatro bloques de tres, en orden AB, BA, AB, BA. Las dos versiones recibieron las mismas preguntas. Cambiaron las instrucciones en los 12 pares y las fuentes de uno.

| Versión | Evidencia completa en el envío | Correctas con citas en menos de 5 s | Mediana de guardado para respuestas devueltas |
| --- | ---: | ---: | ---: |
| 40 · `97dac80` | 11/12 | 3/12 | 3.656 ms |
| 42 · `d91d57c` | 12/12 | 3/12 | 3.766 ms |

La 42 ganó una comparación de observaciones consecutivas y perdió una de redondeo con signo. En la pérdida, la tabla contenía las cifras correctas, pero la explicación confundía redondeo hacia abajo y truncado. La respuesta tardó 5.231 ms. La 40 sufrió un HTTP 503 sin texto. El tamaño del panel y la variabilidad del proveedor limitan la comparación.

La 42 omitió valores anteriores al cambio en varias respuestas. En otras confundió una fracción con un porcentaje, mezcló una cita de implementación con una regla o invirtió el significado de una condición. En las seis conversaciones de arquitectura, requisitos, ideas y encargos mixtos obtuvo 2/6. Entre los fallos hubo una referencia con dos puntos que el lector descartaba y una referencia escrita dentro del ejemplo TypeScript. Las seis conversaciones se excluyen del resultado final.

## Cambios evaluados

La revisión 43 (`8a5d867`) pide relacionar cada entrada con su resultado actual y el que se espera tras el cambio. Para mediciones exige definir agregados y convertir unidades. Distingue la decisión documentada de su despliegue. Mantiene el código opcional en consultas de diseño.

El evaluador local reconoce más expresiones sencillas de JavaScript y TypeScript. Calcula extremos de listas numéricas y registra por separado el retorno y la mutación al ordenar. Puede seguir una llamada al auxiliar y distinguir su resultado del cálculo posterior. Solo usa la gramática admitida y los fragmentos autorizados. No ejecuta código de las fuentes ni respuestas generadas. La normalización de `[cite: N]` se limita a referencias explícitas y válidas en prosa.

En una repetición local de las salidas de la 42, los cálculos completaron dos trazas de listas. Dos salidas antiguas sobre auxiliares fueron rechazadas al exigir los campos de la nueva petición. Se mantuvieron como fallos en el diagnóstico. Los 18 envíos de desarrollo comparados sin conexión conservaron fuentes, preguntas y configuración de generación. La mediana del crecimiento del cuerpo serializado por la herramienta de comparación fue de 127,5 caracteres en ingeniería y 147 en conversación.

El control histórico conservó las 2.466 referencias en los 810 casos sin pérdida. Se ejecutaron 581 pruebas de biblioteca, 34 quedaron excluidas de esa ejecución y los dos controles de auditoría técnica se ejecutaron después por separado.

## Confirmación con preguntas nuevas

Cada serie contiene 18 soluciones de ingeniería, seis trazas y seis comparaciones entre código y requisitos. Se usaron doce proyectos sintéticos distintos entre las dos series. Antes de llamar al proveedor se comprobaron 139 escenarios de 55 preguntas con funciones de referencia escritas para el ensayo. Las otras cinco requirieron verificación manual de tipos, mutación o datos ausentes.

La condición acordada es obtener al menos 24/30 en total y 15/18 en ingeniería en **cada** serie con el mismo ejecutable. La puntuación de ingeniería es un subconjunto del total.

| Medida | Serie A | Serie B | Conjunto |
| --- | ---: | ---: | ---: |
| Toda la evidencia necesaria en la petición | 30/30 | 29/30 | 59/60 |
| Guardadas en menos de 5 s, incluidos mensajes de rechazo | 29/30 | 29/30 | 58/60 |
| Correctas y citadas, sin límite temporal | 23/30 | 14/30 | 37/60 |
| Correctas, citadas y a tiempo | 22/30 | 13/30 | 35/60 |
| Ingeniería con los tres criterios | 13/18 | 6/18 | 19/36 |
| Ejecución con los tres criterios | 3/6 | 4/6 | 7/12 |
| Contraste con los tres criterios | 6/6 | 3/6 | 9/12 |
| Mediana de guardado | 2.938 ms | 3.017 ms | 2.980,5 ms |
| Percentil 90 de guardado | 4.105 ms | 4.656 ms | 4.170 ms |

**No se alcanzó el objetivo sostenido.** La [revisión 40](validacion-ingenieria-revision-40.md) obtuvo 26/60 y 13/36 en ingeniería. Esta vez hubo nueve aciertos más en el conjunto y seis más en ingeniería. La calidad sin reloj pasó de 36/60 a 37/60. Los aciertos fuera de plazo bajaron de diez a dos. Son preguntas diferentes y no se puede atribuir esa diferencia al cambio de código. La segunda serie quedó lejos del mínimo.

El [registro por pregunta](validacion-ingenieria-revision-43.csv) incluye el tipo de encargo, el tiempo desde el clic, la verificación de fuentes y el motivo de la calificación. La marca de archivos citados comprueba presencia, mientras que la valoración exige que cada cita sostenga la afirmación correspondiente. Los 104 extractos vinculados coincidieron literalmente con las líneas de origen. La columna de guardado incluye también la persistencia de un aviso de rechazo. Los dos retrasos, de 5.131 y 6.229 ms, tuvieron el primer texto a los 4.899 y 5.925 ms.

### Dónde se perdieron los 25 casos

| Causa principal | A | B | Observaciones |
| --- | ---: | ---: | --- |
| Contenido incompleto, incorrecto o mal atribuido | 6 | 12 | Faltaron comprobaciones adicionales, hubo cálculos incoherentes y se confundieron decisiones pendientes con reglas aplicables. Varias trazas añadieron conclusiones sobre políticas sin respaldo. |
| Tipo de cita incompatible con el campo | 1 | 3 | Una respuesta puso resultados del código tras el encabezado de la regla. Otras mezclaron fuentes de código y notas. Una de ellas, además, calculó mal la primera cadena tras ordenarla. |
| Evidencia incompleta | 0 | 1 | Una pregunta que pedía primero una salida y luego una solución de coste constante se trató como lectura del código y perdió la regla. |
| Solo tiempo | 1 | 1 | Respuestas correctas y con citas, guardadas después del límite. |

En una pregunta de la serie B la rúbrica daba por hecho que el auxiliar devolvía segundos. El archivo no declara esa unidad. La respuesta tampoco indicó en qué unidad estaba el resultado ni que faltaba documentación. Se mantuvo como fallo. Incluso concediéndole el punto, esa serie quedaría en 14/30 y 7/18. En futuras pruebas las unidades de partida deben estar documentadas o pedirse explícitamente como supuesto.

En otra pregunta se acertó al calcular el porcentaje agregado y se afirmó que no existían observaciones. Las fuentes solo permitían afirmar que no se aportaron. Se mantuvo el criterio estricto también en trazas con resultado correcto pero explicación intermedia falsa.

### Presupuesto y privacidad

Se dedicaron 24 llamadas al diagnóstico por pares, seis al control de conversación y 60 a la confirmación. El registro cuenta 90 solicitudes y 90 intentos, con un máximo de seis en cualquier ventana móvil de un minuto. No hubo reintentos ni errores de cuota. Solo se usaron documentos ficticios. El registro publicado omite el contenido de los proyectos, las credenciales, los identificadores del proveedor y las rutas locales.

## Revisión 44 posterior a la medición

Se separan las instrucciones para seguir una ejecución y comparar con una decisión. En una comparación se evalúa primero la regla vigente y se describen aparte las propuestas. Se conserva el contexto de diseño cuando la consulta combina un ejemplo de ejecución con una modificación, un límite de complejidad o una solicitud de comprobación. Se distinguen las preguntas en español sobre efectos secundarios de las órdenes de modificación. En preguntas sobre cambios se piden las comprobaciones adicionales aunque estén expresadas con palabras. La cita de una regla se reserva para el campo de requisitos.

En la primera reconstrucción local se enviaban todas las fuentes en 59 de los 60 casos y el tipo de encargo coincidía con la rúbrica en 59. El origen de los dos fallos era distinto. El selector podía tratar como simple ejecución el primer tramo de una petición de algoritmo. En otra pregunta, un verbo ambiguo activaba una comparación. Se unificó la clasificación de las peticiones mixtas y se acotó la detección de reglas.

En la reconstrucción final se conservaron todas las fuentes exigidas en los 60 cuerpos. Se comprobó que las instrucciones pedían 36 soluciones, 12 trazas y 12 contrastes en los casos correspondientes. Los fragmentos adicionales se redujeron de cinco a dos. El control de 810 preguntas mantuvo las 2.466 referencias completas. Pasaron 583 pruebas de biblioteca, con 34 excluidas por defecto, y también pasaron las dos auditorías técnicas específicas.

Estos datos miden el contenido del envío, no la calidad de una respuesta generada. Las preguntas ya examinadas quedaron retiradas de la evaluación en vivo. Ninguna mejora se atribuye al modelo hasta repetir la prueba con preguntas nuevas.

## Siguiente control

Con la cuota renovada, contrastar las revisiones 43 y 44 sobre los mismos problemas de desarrollo antes de elegir una compilación. Revisar la integridad de las unidades, la distinción entre contar y sumar, las mutaciones, los casos límite, las fuentes de las funciones auxiliares y la ausencia de observaciones. Mantener el rechazo de citas incompatibles y comprobar que las fuentes elegidas por el usuario se conservan. Evaluar por separado conversaciones sin código y peticiones mixtas. Congelar otras dos series nuevas para la confirmación y cruzar sus tiempos solo después de la corrección.

Para repetir los controles sin proveedor en un Mac con el [entorno de desarrollo](DEVELOPMENT.md) preparado, ejecutar desde la raíz del proyecto.

```sh
python3 -B src-tauri/tests/fixtures/technical-qa/prepare.py --check
python3 -B src-tauri/tests/fixtures/technical-qa/audit_requests.py --require-complete
(cd src-tauri && cargo test --locked --offline --lib)
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored)
```
