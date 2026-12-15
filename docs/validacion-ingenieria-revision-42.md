# WhisperBuddy · Revisión 42 de las respuestas técnicas

## Qué se comprobó el 2026-12-15

La revisión 42 es una candidata local sobre la 0.1.67. La [última medición con Gemini 3.5 Flash-Lite](validacion-ingenieria-revision-40.md) corresponde a la revisión 40. Obtuvo 14/30 y 12/30 en las dos series, con 7/18 y 6/18 en ingeniería. Se mide desde la acción en la interfaz hasta el guardado de una respuesta correcta con citas, en menos de 5.000 ms. Los anticipos quedan fuera.

En esta revisión se inspeccionó la petición que construye la app, deteniéndola antes de conectar, y se volvió a procesar la salida ya recibida. Estas pruebas no miden respuestas nuevas ni la latencia del proveedor. El presupuesto diario del ensayo tenía 119 reservas de 120, con 116 solicitudes realizadas. Se conservaron las reservas y no se solicitó otra generación.

## Cómo cambia la respuesta

| Petición | Qué se pide al modelo |
| --- | --- |
| Arquitectura propuesta | Responsabilidades, flujo, principal coste de la decisión y cómo contrastarla |
| Requisitos | Separar necesidades confirmadas, criterios observables y preguntas pendientes |
| Ideas | Alternativas viables, diferencias y criterio para elegir, respetando la cantidad solicitada |
| Consulta sobre lo acordado | Explicar los hechos respaldados y las lagunas, sin inventar una decisión |
| Diseño e implementación | Explicar la decisión y separar la implementación solicitada |
| Corrección concreta | Explicar el comportamiento, la regla, el cambio y sus resultados |
| Medición o prueba aislada | Precisar procedimiento o casos esperados, sin deducir valores reales ausentes |

El clasificador reconoce expresiones en español e inglés. La mención de un lenguaje como Rust o una fuente Git no exige por sí misma una implementación. Se respetan las peticiones de contestar sin código. En el formato breve y en el estructurado se evita exigir un parche en una conversación de diseño. Un modelo puede apartarse de las instrucciones y una formulación ambigua puede clasificarse mal.

Para las consultas de ejecución, la selección conserva los archivos preferidos explícitamente y evita mezclar decisiones incidentales con la salida del código. La auditoría y la app usan la misma función para seleccionar fuentes. En una comparación se pide el par de resultados por entrada, incluidas las coincidencias. En los cambios se detallan unidades, acumulación frente a recuento, argumentos transformados por auxiliares, alcance de la edición y valores al cruzar el límite cuando corresponda.

## Cálculos, citas y rechazos

El evaluador local solo admite una gramática limitada de expresiones de JavaScript y TypeScript. Nunca ejecuta código de un repositorio ni del modelo. Solo adjunta los resultados al mensaje final cuando la declaración autorizada está citada. Para una propuesta separa la expresión de sustitución del código que describe el estado actual. Si no puede comprobar la sustitución puede presentar únicamente los valores actuales. La cita identifica el código de partida. La propuesta sigue siendo del modelo.

Se reconocen índices literales, comparaciones del tamaño de una selección, series numéricas y ecuaciones explícitas con redondeo. La app puede delimitar una serie de listas que coincide con las entradas verificadas. Un número suelto entre corchetes no adquiere autoridad como cita. Una referencia desplazada del requisito solo se puede separar si hay una única nota vinculada y aprobada, una frase literal identificable y resultados actuales y propuestos verificables para las entradas. El usuario ve la frase de la fuente y el cambio por separado. Los resultados de ejemplo no prueban la corrección general del algoritmo.

## Reproducción de la muestra anterior

Se procesaron los 56 textos completos con las fuentes numeradas de sus solicitudes originales. Se mantuvo la ruta histórica para interpretar la salida, sin generar una respuesta hipotética para una petición que ahora es distinta.

- Los 36 textos previamente calificados como correctos y citados siguieron siendo aceptados. La aceptación del formato tampoco acredita la calidad de los demás.
- A15 recuperó la distinción entre índices, listas y referencias. A23 separó la regla documentada de la expresión propuesta. El tiempo original de A15, 5.150 ms, sigue fuera de plazo.
- En B12 se pudieron mostrar las dos salidas actuales omitidas y evaluar las propuestas. En A29 se detectó una igualdad falsa con truncamiento negativo. B21 incumplía una restricción de operaciones. B14 y B26 contenían una prueba sin el cambio exigido.
- Los cuatro flujos incompletos siguen siendo fallos. Ningún ejemplo reproducido modifica las calificaciones originales.

## Controles locales

| Control | Resultado |
| --- | --- |
| App con captura previa al envío | 108 cuerpos de petición preparados sin red y sin respuestas simuladas |
| Conversación | 24/24 con el encargo y la indicación de formato previstos. 19 en prosa, tres encargos mixtos y dos correcciones |
| Dos series históricas | 60/60 con las fuentes exigidas y la tarea esperada. Se corrigieron dos mediciones y tres cambios confundidos con pruebas |
| Otros controles de preparación | 12 casos de prueba inicial y 12 de desarrollo con los archivos y la tarea esperados |
| Banco amplio | 788/810 con todos los fragmentos. Se conservaron 2.431/2.466 fragmentos de referencia, sin perder ninguno respecto al control anterior. Faltan 17 de Markdown y 18 de TypeScript |
| Variaciones de redacción | 180 peticiones locales, 90 por configuración de Flash-Lite 3.1 y 3.5. Se comprobaron versiones naturales, explícitas y entrecomilladas |
| Pruebas automáticas | 575 de Rust, seis adicionales de auditoría local, 20 de Python y 199 de interfaz superadas. La ejecución general de Rust excluye 34 pruebas, de las que se ejecutaron esas seis por separado. Una de interfaz quedó omitida |

En las 12 consultas históricas de ejecución, las siete notas incidentales dejaron de enviarse. Esos siete casos pasaron al perfil de razonamiento bajo que la app ya usaba para lecturas breves exclusivamente de Git. En B26 se recuperó la nota necesaria para el cambio. Ocho solicitudes pudieron delegar al cliente el detalle de los cálculos escalares actuales.

### Tamaño de las peticiones

Mediana en bytes del JSON serializado en UTF-8 sin espacios adicionales, sobre los mismos 60 casos. La primera iteración y la final de la 42 conservaron idénticos el contexto, la pregunta y la configuración de generación. Solo se acortaron instrucciones entre esas dos capturas para estos casos.

| Muestra | Revisión 40 | Primera iteración local | Revisión 42 final |
| --- | ---: | ---: | ---: |
| Ingeniería, 36 casos | 2.251,5 | 2.426 | 2.191 |
| Ejecución, 12 casos | 1.753 | 1.581,5 | 1.507,5 |
| Contraste, 12 casos | 1.752,5 | 1.823,5 | 1.749,5 |
| Conjunto, 60 casos | 2.000,5 | 2.271 | 2.011 |

En ingeniería la mediana cayó un 9,7 % frente a la primera iteración y un 2,7 % frente a la 40. En el conjunto completo quedó un 0,5 % por encima de la 40. Los bytes no miden tokens, precisión ni tiempo de respuesta. Las preguntas reutilizadas sirvieron para detectar regresiones y se excluyen de la próxima confirmación.

## Próxima medición en vivo

1. Comprobar el saldo tras la renovación y el margen semanal. Usar proyectos ficticios aislados, sin datos de usuario. Máximo de 120 solicitudes al día, ocho por minuto, reserva de al menos 50 solicitudes y 5 % semanal. Detenerse ante un 429. No reintentar preguntas de evaluación.
2. Comparar la 40 y la 42 en doce problemas de desarrollo. Repartirlos en cuatro bloques de tres. Alternar referencia y candidata en orden AB, BA, AB, BA. Conservar posición, versión, cuerpo de petición, motivo de terminación y tiempos. Revisar a ciegas las pérdidas por caso.
3. Evaluar por separado seis consultas de diseño, requisitos, ideas y encargos mixtos. Revisar si se respetó el formato pedido y si cada hecho se apoya en una fuente. No sumar estos casos al resultado de confirmación.
4. Congelar la compilación elegida, las rúbricas, las preguntas y los archivos antes de la confirmación. Ejecutar dos series nuevas de 30, cada una con 18 de ingeniería, seis de ejecución y seis de contraste. Puntuar las dos sin cambiar la candidata. Cada serie debe alcanzar 24/30 y 15/18 de ingeniería con citas correctas en menos de cinco segundos. Contar también rechazos, errores, citas insuficientes y tardías.

La comparación, el control de conversación y la confirmación suponen 90 intentos si el saldo permite completar las tres fases.
