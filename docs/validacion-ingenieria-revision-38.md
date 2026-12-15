# Ingeniería con Gemini · Revisión 38

**Candidata local, sin resultado nuevo en vivo.** El último 2/4 corresponde a Flash-Lite 3.1 y la revisión 36. La [revisión 37](validacion-ingenieria-revision-37.md) ya resolvía la separación de rótulos en una misma línea. La 38 trabaja en el contenido de las peticiones y la comprobación de las soluciones. El objetivo sostenido sigue abierto.

## Dónde se perdieron los dos aciertos

Los tiempos son milisegundos acumulados desde la invocación. La preparación ya incluye la búsqueda. El fin incluye guardar y releer la respuesta. Las cuatro solicitudes terminaron con HTTP 200, sin reintentos. Se conservan las [mediciones históricas](ingenieria-revisiones-34-36.csv).

| Caso | Búsqueda | Petición iniciada | Primer texto | Fin | Tokens de razonamiento | Resultado |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| F1 · Predicado sobre lista | 8 | 38 | 6.156 | 6.439 | 509 | Rechazo y retraso |
| F2 · Cambio del auxiliar | 11 | 13 | 1.858 | 2.035 | 583 | Acierto |
| F3 · Media mensual | 7 | 9 | 6.450 | 6.714 | 826 | Retraso y método ambiguo |
| F4 · Grupos parciales | 7 | 9 | 1.896 | 2.182 | 564 | Acierto |

En F1 y F3 transcurrió más del 95 % del tiempo antes del primer texto. Las cabeceras llegaron en ese mismo instante. Incluso con presentación y persistencia instantáneas, ambas habrían incumplido el plazo. La traza disponible no permite repartir la espera entre transporte, cola del proveedor y generación. F1 usó menos tokens de razonamiento que las dos respuestas rápidas.

**F1.** La combinación de longitud positiva y predicado universal era correcta. En una lista vacía, `every` por sí solo devuelve verdadero. La respuesta traía dos referencias de tipos distintos bajo un mismo renglón y el cliente de la 36 la rechazó por `wrong_source_type`. La 38 mantiene la separación de la 37, reconoce una comparación explícita de longitud combinada con `every` o `some` sobre la misma lista y comprueba pares de entrada y salida incluso en una misma línea. El evaluador solo interpreta operaciones admitidas con enteros literales. No ejecuta el repositorio. Una expresión fuera de alcance queda sin verificar.

**F3.** Las fuentes daban el evento y la norma, sin observaciones ni nombre de columna. La respuesta propuso `completion_date` y dejó implícito si las exclusiones se aplicaban a la suma y al recuento. El cálculo correcto selecciona trabajos terminados durante febrero de 2024 en UTC, desde el 1 de febrero incluido hasta el 1 de marzo excluido, elimina las simulaciones y divide la suma de esperas en segundos entre el número de trabajos de ese mismo conjunto. Sin trabajos válidos no hay media. La candidata deriva los límites para meses inequívocos con una política UTC, pide el mismo filtro a ambos términos y señala como ilustrativos los nombres de columna en formato `snake_case` o `camelCase` entre comillas de código que no constan en la pregunta ni en las fuentes. Este aviso no verifica el significado de una fórmula libre ni detecta todos los posibles nombres inventados.

## Alcance y controles sin red

Solo se acorta la instrucción en consultas compactas con una regla identificada, sin conversación previa ni auxiliares identificados, cuando hay ejemplos calculados de listas o un mes UTC derivado. Se exigen las referencias de implementación y de normativa por separado. La candidata usa `LOW` en estos casos de Flash-Lite 3.5 y mantiene el máximo de 1.536 tokens del control `MEDIUM`. El efecto sobre calidad y latencia se tiene que medir.

- En la reconstrucción de F1 y F3 las instrucciones pasaron de 1.288 a 743 bytes y de 1.231 a 597 bytes, respectivamente. Son tamaños de instrucciones, no del cuerpo entero. Las 13 salidas completas históricas se pudieron representar con sus referencias. Se rechazó una copia alterada con resultado incorrecto para la lista vacía.
- En la auditoría de 810 preguntas se conservaron los 2.431 de 2.466 pasajes de referencia que ya se enviaban y las categorías previstas. Hubo 788 preguntas completas y 22 con faltantes. Se activó la variante en 23 casos de ingeniería, 22 de medición y uno de listas. Los 180 controles de redacción conservaron su objetivo. Se reproducen con los [comandos de la revisión 37](validacion-ingenieria-revision-37.md#control-local-y-criterio-de-publicación).
- Pasaron 565 pruebas activas de Rust, seis pruebas técnicas adicionales sin red y 20 de Python. Se recompiló la aplicación normal de macOS, se verificó la firma local y se comprobó que el ejecutable no contiene el modo de ensayo.
- En ocho problemas nuevos de desarrollo se prepararon 24 peticiones sin transmitirlas. Frente a la 37 se conservaron pregunta, fuentes, ejemplos y límite de salida. Se dejó aparte el intervalo derivado. La media del tamaño de instrucciones pasó de 1.206,75 a 578,75 bytes. En las dos variantes de la 38 los cuerpos coincidieron al retirar exclusivamente `thinkingLevel`. Un ensayo independiente de guardado usó el simulador local. Ninguna de estas comprobaciones puntúa como acierto de Gemini.

## Validación pendiente con Flash-Lite 3.5

1. Confirmar cuota disponible. Probar primero la 37 y la 38 con las ocho preguntas de desarrollo, las dos en `MEDIUM`, y la 38 con `LOW`. Alternar el orden. Registrar pérdidas por pregunta frente al control y revisar a ciegas antes de tomar una decisión. Conservar la configuración anterior si no se demuestra una ventaja. Un cambio posterior exige confirmar otra vez la candidata en desarrollo.
2. Congelar el mismo ejecutable para dos series inéditas de 30. Cada una tiene 18 problemas de ingeniería, seis lecturas y seis contrastes. Las rúbricas y las referencias mínimas se fijan fuera de los repositorios y las notas de prueba. Las series quedan separadas del desarrollo. Si se ajusta la candidata tras ver resultados, hacen falta series nuevas.
3. Medir desde el clic en el formulario de pregunta hasta la confirmación de persistencia en `wb_answers`. El ensayo usa el formulario real dentro de una WebView aislada, con el cliente de la aplicación y los comandos de producción. Excluye la pintura de la biblioteca completa. Registrar por separado búsqueda, primer texto, fin de generación y guardado. Un anticipo no cuenta.
4. Revisar la respuesta sin mostrar variante ni tiempos. Exigir comportamiento actual, propuesta ejecutable cuando proceda, todas las restricciones y comprobaciones pedidas. Para métricas, comprobar evento, población, exclusiones, unidad, fórmula y datos ausentes. Verificar cada cita contra la línea pertinente. Un revisor independiente debe confirmar el contenido antes de dar el resultado por validado. Los errores, rechazos, citas insuficientes y respuestas de 5.000 ms o más cuentan como fallos. Ningún reintento sustituye la primera respuesta.
5. Cada serie debe alcanzar **24/30 en total y 15/18 en ingeniería** con todos los criterios a la vez. Informar por serie y categoría. Una serie incompleta o una media agrupada no acredita el objetivo.

La primera comparación y las dos series requieren 84 solicitudes si se completa el diseño previsto. El presupuesto diario del ensayo es de 120, con un máximo de ocho por minuto, reserva de al menos 50 solicitudes disponibles y parada ante un 429. Solo se usan proyectos y notas ficticios en un almacén aislado. Los contenidos completos de las peticiones, las respuestas privadas de evaluación y los instaladores instrumentados quedan fuera de Git.
