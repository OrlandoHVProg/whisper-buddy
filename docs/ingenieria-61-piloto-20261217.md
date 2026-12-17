# Ingeniería con Gemini · Control de servicio del 2026-12-17

**Se detuvo el piloto al terminar la primera pregunta.** Tres de las cuatro configuraciones tardaron más de cinco segundos en recibir el primer texto. La cuarta, 60 Breve, guardó la respuesta en 1.871 ms y describió mal los dos resultados del código original. Ninguna superó la prueba conjunta en esta pregunta. No hay base para ordenar las versiones ni estimar un porcentaje sostenido.

El [registro del piloto](ingenieria-61-piloto-20261217.csv) conserva las 48 posiciones previstas. Cuatro tienen medición y 44 figuran sin envío. La reserva de dos series adicionales de 30 preguntas sigue intacta. El objetivo exige al menos 24 respuestas correctas, con respaldo verificable y guardadas en menos de 5.000 ms en **cada** serie con el mismo binario y configuración.

## Qué recibió Gemini

Se congelaron doce preguntas sintéticas, seis en cada idioma, sus fuentes, las rúbricas y los órdenes ABCD, BDAC, CADB y DCBA repetidos tres veces. Se hicieron dos revisiones adversariales previas del protocolo con Opus 5.5, primero general y luego específica. En las copias de ensayo se desactivaron los reintentos y se usó el formulario de la app con el historial aislado por intento. Se comparó lo guardado con la relectura y con los registros de SQLite. La biblioteca de la aplicación instalada quedó fuera de la prueba.

En seco, el filtro de Estándar descartó una nota en la pregunta 6 y cambió el orden de los pasajes en la 7. Para separar esa diferencia de la generación, el montaje del piloto conservó en las cuatro variantes los pasajes autorizados anteriores a ese filtro. La selección normal se registró aparte. **La pregunta enviada tenía exactamente el mismo cuerpo que en la ejecución sin ese ajuste** para cada variante.

[La comprobación de parejas](../src-tauri/tests/fixtures/technical-qa/paired_requests.py) confirmó las mismas preguntas, modelo, archivos, líneas, texto y orden en las doce comparaciones en seco. Los cuatro cuerpos de la pregunta enviada coincidieron con los ensayados, antes del envío y al verificar su registro.

| Comparación en seco | Qué cambió |
| --- | --- |
| A frente a B | Instrucciones en los doce casos y una pista local de cálculo en uno. Mismo presupuesto de generación. |
| B frente a C | Mismo binario. Cambiaron las instrucciones y la configuración de los doce casos. Estándar usó MEDIUM y 2.560 tokens máximos. Breve usó LOW y 640. |
| C frente a D | Configuración y pasajes idénticos. Cambiaron las instrucciones de diez peticiones y las otras dos coincidieron en todo. |

## Resultado real de una pregunta

| Variante | Recuperación | Primer texto | Fin de la consulta | Historial releído | Tokens de entrada / salida |
| --- | ---: | ---: | ---: | ---: | ---: |
| A · 44 Estándar | 15 ms | 8.109 ms | 8.265 ms | 8.270 ms | 493 / 117 |
| B · 57 Estándar | 14 ms | 8.641 ms | 8.990 ms | 8.994 ms | 483 / 155 |
| C · 57 Breve | 9 ms | 7.248 ms | 7.490 ms | 7.495 ms | 490 / 112 |
| D · 60 Breve | 9 ms | 1.005 ms | 1.866 ms | 1.871 ms | 512 / 132 |

Los tiempos del primer texto corresponden al reloj interno de la petición. El fin de la consulta y la comprobación en el historial se midieron desde el clic. La relectura añadió entre cuatro y cinco milisegundos. Hubo cuatro HTTP 200 con final STOP, sin 503 ni 429. En los tres casos lentos el plazo ya se había cumplido antes del primer texto. El registro no permite separar red, cola del proveedor y razonamiento. Se aplicó la parada prevista cuando al menos la mitad llegara tarde. No se repitió ninguna solicitud.

La calificación se fijó con identidades aleatorias y sin mostrar tiempos. Se usó el [componente real de citas](../src/whisperbuddy/AnswerText.tsx) para contar solo enlaces dentro del texto. Se cotejaron las líneas y el contenido de cada cita, incluido el commit de Git. Los cuatro textos enlazaban las dos fuentes y los cuatro pasaron el verificador de su versión. Un enlace correcto no garantiza que la afirmación esté respaldada.

- **A** calculó bien los valores y propuso la fórmula correcta. Mezcló idiomas y presentó como parte de la decisión una instrucción sobre magnitudes y totales con signo que no figuraba en la nota.
- **B** también acertó los valores y la propuesta. Añadió como requisito una aprobación previa que la fuente no exigía. La exigencia sobrevivió al guardado.
- **C** acertó la fórmula propuesta y sus dos resultados, pero erró el segundo resultado de la función original.
- **D** acertó la fórmula propuesta y sus dos resultados, pero erró los dos valores actuales. La función multiplicaba por un coeficiente decimal y sumaba una constante. El lector no calculaba esa expresión y aceptó la descripción del modelo.

## Revisión local 61

El [evaluador acotado](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs) admite constantes decimales en ejemplos numéricos y valida una propuesta expresada como retorno o como función completa con la misma firma. No ejecuta código de las fuentes ni de las respuestas. Deja sin calcular operaciones no admitidas y resultados que exigirían adivinar el redondeo.

Si falla una lista simple de resultados actuales, [la reconstrucción](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic/verified.rs) exige la cita de la declaración y recalcula toda la serie. Solo reemplaza la lista si también comprueba la fórmula propuesta y sus resultados para las mismas entradas y en el mismo orden. La interfaz identifica el cálculo local. Esta comprobación establece la coherencia de los ejemplos, sin demostrar que el cambio resuelva todos los casos posibles.

Se eliminaron instrucciones genéricas que el modelo trasladaba a la respuesta como requisitos. El lector comprueba afirmaciones de aprobación obligatoria y puede recuperar la cita textual breve de una decisión cuando el modelo la explica en otro idioma. La selección de fuentes distingue una petición de datos pendientes después de una llamada con entradas literales.

Al releer las mismas cuatro respuestas, la 61 corrigió las dos listas erróneas y rechazó la exigencia de aprobación inventada. En A sustituyó la paráfrasis por la decisión original y quedó una explicación parcial en inglés. No se cambia ninguna nota del piloto. La 61 aún no tiene mediciones nuevas de generación ni latencia.

### Controles independientes de la generación

- Se conservaron las salidas de 358 intentos históricos, incluidos los 183 aciertos, cinco controles y 1.156 casos adicionales en ambos modos. Las 3.038 comparaciones de texto coincidieron con [la revisión 60](ingenieria-60-semantica-20261217.md). La comprobación de las peticiones mantuvo preguntas, pasajes, modelo y configuración.
- En otros 327 casos hubo cuatro diferencias revisadas. Tres listas antes rechazadas mostraron los valores recalculados y una respuesta añadió el resultado de la propuesta al cálculo local. Los otros 323 textos se conservaron.
- En 144 controles con doce fórmulas sintéticas y dos idiomas, se conservaron las 24 respuestas válidas, se reconstruyeron 24 trazas erróneas y se rechazaron las 96 variantes con un resultado esperado incorrecto, una fórmula incorrecta o una cita ausente. Estos controles usan variantes de las mismas preguntas.
- Al reconstruir desde los archivos las doce preguntas con la selección normal de la 61, tanto Estándar como Breve enviaron las 25 referencias requeridas y 26 pasajes. La nota que Estándar omitía en la pregunta 6 ya aparece en la petición. El orden de la 7 sigue dependiendo del modo. La primera petición contiene los dos resultados actuales comprobados en el Mac.
- Pasaron 629 pruebas de Rust y las 30 de las herramientas de evaluación en Python. De las 34 pruebas omitidas en la ejecución general de Rust, se ejecutaron aparte y pasaron las tres de intención, verificación y regresión técnica.
- La auditoría sin red de 810 preguntas recuperó y envió los 2.466 pasajes previstos sin cambios y acertó las 810 rutas. Marcó para revisión 17 indicaciones sobre políticas y cinco sobre propuestas que quedan fuera de las referencias. Esta auditoría mide la preparación de las peticiones.

### Identificación de las compilaciones de ensayo

Los identificadores corresponden a los ejecutables instrumentados de este Mac. B y C usaron el mismo binario. Ninguno se distribuyó.

| Uso | Base | SHA-256 del ejecutable |
| --- | --- | --- |
| A · 44 | `bc65954` | `27ac2e987f05ab3a1ba34838f550d022efeb964c687d58d0f59b84f2e21535dc` |
| B y C · 57 | `0390905` y cambios de Polar | `421765cde59349386ad6ebfa23d73689d3cf82e76508f37437009172d1afe41f` |
| D · 60 | `0390905` y revisión semántica | `87bcc44b219cf5874f38df8364b8dec21b3d11741622905db050b0af0a36b19e` |
| Solo sin conexión · 61 | `0390905` y revisión local | `bf88ee650c58d0637bb3587965183754e946f897d281953e5d4dcd0436754d68` |

La siguiente comparación deberá usar preguntas inéditas, conservar las referencias de las tres configuraciones anteriores y medir de nuevo la candidata. Las dos series de confirmación siguen reservadas. Para iniciarlas, la candidata debe acertar al menos 10 de las 12 preguntas en plazo con citas e igualar o superar a todas las referencias en esa medida. El cambio de día de cuota no demuestra una mejora en el tiempo de respuesta.
