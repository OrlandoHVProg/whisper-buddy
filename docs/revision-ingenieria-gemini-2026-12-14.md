# Dónde pierde precisión WhisperBuddy al responder sobre código

2026-12-14 · Revisión local de `74e2342` · macOS Apple Silicon · Gemini 3.5 Flash-Lite · Longitud estándar

**La aplicación puede inducir un error aun cuando recupera el código correcto.** Encontramos una instrucción que prohíbe arreglar lo que el usuario ha pedido corregir, ejemplos que atribuyen al auxiliar los argumentos de quien lo llama y respuestas que sobreviven a la validación con dos resultados incompatibles. Los tres problemas se reproducen sin consultar al proveedor.

El diagnóstico cubre preguntas escritas independientes sobre TypeScript y Markdown. La revisión añade pruebas y documentación. La aplicación conserva su comportamiento. La cifra de respuestas correctas, citadas y completas en menos de cinco segundos sigue pendiente de una evaluación independiente.

## 1. Contexto y orden de las fuentes

[El simulador](../src-tauri/src/whisperbuddy/local_context/technical_coverage.rs#L126) consulta hasta ocho fragmentos. Registramos las coincidencias antes y después de [seleccionar las fuentes](../src-tauri/src/whisperbuddy/memory/technical/selection.rs#L461) y volvimos a buscarlas en el [JSON final](../src-tauri/src/whisperbuddy/providers/tests.rs#L3279). Cada coincidencia exige la ruta esperada y el texto literal dentro de un mismo extracto. La pregunta, las pistas y los cálculos quedan fuera. Solo un cuerpo de petición por pregunta y por pasada cuenta para el total.

| Preguntas publicadas | Casos | Referencias presentes / exigidas | Con todas | Solo primeras 3 | Solo primeras 4 |
|---|---:|---:|---:|---:|---:|
| Solución de ingeniería | 450 | 1.432 / 1.458 | 434 | 377 | 425 |
| Lectura | 150 | 363 / 364 | 149 | 147 | 148 |
| Contraste | 150 | 516 / 524 | 145 | 133 | 143 |
| Total | 750 | 2.311 / 2.346 | 728 | 657 | 716 |

Las 35 ausencias, 18 en código y 17 en notas, ya se observan en la primera lista recuperada. La selección y la serialización preservan exactamente las mismas coincidencias en las 750 preguntas. En 11 casos completos, el primer fragmento carece de una coincidencia exigida. Contar solo si el primer archivo parece adecuado ocultaría ese matiz.

Las dos últimas columnas simulan cortar la lista ordenada sin repetir la búsqueda. Un tope de tres dejaría 71 preguntas adicionales incompletas, 57 de ingeniería. En dos capturas de la candidata, 748 cuerpos coincidieron byte por byte. En Marea S10 variaron dos archivos secundarios y en Transfer C10 cambió el orden de dos notas. En una segunda comparación de dos pasadas coincidieron también 748 cuerpos, pero cambiaron otros dos casos, Nexo T06 y Summit I06. La cobertura total fue la misma en las cuatro pasadas. Conviene comparar cada petición por separado cuando se midan cambios de versión.

**Las pistas pueden apuntar a otro tema.** En una pasada, `named_code` señaló algún archivo ajeno a la lista mínima en 54 preguntas y `check_policy` en 38. Son señales para revisar, pues un archivo adicional puede ser útil. En Blind P05 sobre una lista de espera, el primer extracto contiene la implementación correcta. La guía señala también la política de recordatorios por correo y marca como código nombrado el del aforo de grupos. En Reserve B06, la única relación de llamada señalada corresponde a transposición musical. La pregunta pide agrupar acordes por voz.

**Decisión recomendada.** Mantener el límite de recuperación y separar las referencias disponibles de las que pueden orientar el cálculo. La guía debería derivarse del punto de entrada, las llamadas alcanzables y las decisiones aplicables. Cuando dos módulos coincidan solo por vocabulario común, conservar los fragmentos y omitir la pista dudosa. Para una regla ausente, diferenciar una decisión desconocida de una regla aprobada.

## 2. Qué orden recibe el modelo

La etiqueta general de lectura o ingeniería coincidió 750 veces con el tipo de la pregunta. Esa comprobación pasa por alto las instrucciones que se agregan después. De 450 soluciones, 387 recibieron la plantilla de corrección, 54 la de medición, siete la de pruebas y dos un esquema de pasajes. En 323 las instrucciones ocuparon más bytes que el contexto. Las medianas fueron 1.456 y 947 bytes. El tamaño en bytes por sí solo no mide la dificultad ni el tiempo de respuesta.

| Prueba con la misma función | Instrucción observada en el cuerpo final | Consecuencia |
|---|---|---|
| Cambiar «límite» por «estimación» con un valor de 20 y una petición explícita de corregir. También en inglés. | Pasa de corregir a diseñar una medición en los tres contextos ensayados. | Se solicitan zona horaria, población e intervalo para un cálculo con una entrada conocida. |
| «Aplica la regla en cost proponiendo un cambio y verifica los resultados». | Pide únicamente pruebas y prohíbe prescribir un cambio, con y sin nota. | Cumplir literalmente la instrucción deja fuera parte de la pregunta. |
| Mantener la pregunta sobre `cost` y añadir una función `buckets` ajena con redondeo. | Se añade una comprobación de redondeo y desaparece la petición de una expresión evaluable. | Una función secundaria cambia el trabajo encomendado a Gemini y desactiva la comparación local. |

El [detector de estimaciones](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L728) reconoce palabras en toda la pregunta. En [la elección de plantilla](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L1105) esa señal puede imponerse incluso a una corrección explícita. El [análisis de objetivos](../src-tauri/src/whisperbuddy/providers/flash_code/objectives.rs#L14) separa las cláusulas, pero la plantilla vuelve a escoger una única tarea. El código de [operaciones](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L647) inspecciona los dos primeros fragmentos de Git. La [selección de la expresión](../src-tauri/src/whisperbuddy/providers/code_answer/compact.rs#L93) exige que solo haya uno.

En las baterías publicadas, Pino D01 pide cambio y comprobación, Hiedra X08 pide implementar y probar, y ambas reciben la prohibición de corregir. Faro Q10 trata una estimación de duración como una entrada y pide dos resultados corregidos. Recibe instrucciones para observar una población. Los ejemplos de la tabla se crearon aparte para aislar las causas. No se usaron como medida de generalización.

**Decisión recomendada.** Crear un único plan con objetivos compatibles. El primer paso obtiene la salida actual con los datos aportados. El segundo identifica la regla con su fuente y especifica el cambio solicitado. El tercero vuelve a aplicar el cambio a las mismas entradas y añade una prueba solo cuando corresponda. Una métrica histórica sin datos requiere indicar qué falta y cómo medirla. La palabra «estimación» por sí sola no determina ese caso.

El cliente ya puede [añadir la etiqueta de propuesta](../src-tauri/src/whisperbuddy/providers/code_answer/compact.rs#L250). El experimento de simplificación debería retirar del mensaje breve esa exigencia de presentación y la obligación de encajar cualquier corrección en tres frases. Conservar idioma, citas explícitas, aislamiento de instrucciones dentro de las fuentes y verificación del resultado. Medir por separado la selección de tarea y el formato permite atribuir los efectos.

## 3. Qué debería calcular el Mac y qué debe resolver Gemini

**Los argumentos pueden cambiar al entrar en otra función.** En Pino D04, `penalty(n)` devuelve `ticks(n+1)` y `ticks(n)` devuelve `n*5`. La pregunta proporciona 0, 2 y 3 al llamador. El contexto incluye ambas definiciones y su enlace. Sin embargo, [el generador de series](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs#L524) añade al auxiliar resultados 0, 10 y 15. Los argumentos efectivos son 1, 3 y 4 y los resultados pedidos son 5, 15 y 20. La aritmética de las llamadas inventadas es correcta. El error está en asociar las entradas del usuario a otra función.

Una segunda prueba mantiene `bill(3)` y cambia solo la expresión enviada a `cost`. Para `n`, `n+2` y `n*2`, la pista siempre fue `cost(3)`. Solo la primera coincide. Si el evaluador desconoce la transformación, conviene omitir esa pista y dejar las dos definiciones a disposición del modelo.

**La cobertura local es pequeña.** En las 750 peticiones hay 42 con `input_series` inferidas y ninguna con llamadas literales verificadas en `checked_examples`. De 450 soluciones, 23 reciben una serie y 14 solicitan una expresión que permita comparar el antes y el después. Incluso en esas 14, [recalcular](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs#L571) depende de que la respuesta devuelva una expresión compatible. El recuento no demuestra que esas soluciones sean correctas.

**Una respuesta aceptada puede contradecir su propio cálculo.** Probamos el mismo hecho, `fee(3) = 4`, con ocho redacciones y dos orígenes de la entrada, alternando la respuesta correcta y el resultado falso 5. Se usaron el verificador de borrador y el de respuesta final de la aplicación.

| Entrada | Correctas admitidas | Contradicciones detectadas | Contradicciones aceptadas |
|---|---:|---:|---:|
| Llamada literal | 8/8 | 4/8 | 4/8 |
| Serie inferida | 8/8 | 1/8 | 7/8 |

Las 11 contradicciones aceptadas también superaron el control del borrador al suministrar el texto completo como un bloque. En cuatro, el texto decía 5 y debajo aparecía el cálculo local correcto `4 → 6`. Es un ensayo deliberado de sensibilidad al formato. Su frecuencia en respuestas reales queda sin medir.

- [La comprobación de igualdades](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs#L624) necesita espacios alrededor del signo igual. Para llamadas solo consulta las entradas literales verificadas.
- [El control de varias líneas](../src-tauri/src/whisperbuddy/providers/code_answer/arithmetic.rs#L696) se omite si alguna línea no es una igualdad. Así evita tratar una negación o un contraejemplo como una afirmación. También deja pasar un error seguido de una propuesta.
- [El renderizado](../src-tauri/src/whisperbuddy/providers/code_answer/compact.rs#L229) puede añadir una tabla de cálculo sin reconciliarla con las afirmaciones anteriores. Los controles de citas inexistentes, citas solo a notas y respuestas sin fin confirmado sí rechazaron los ejemplos inválidos.

**Decisión recomendada.** El Mac debe vincular la entrada al símbolo y a su fuente, propagar argumentos únicamente dentro de la gramática segura y calcular cada valor compatible una vez. Gemini debe explicar el defecto, formular el cambio y justificar la regla con su cita. Para expresiones verificables, separar los campos actuales, la propuesta y sus pruebas, y componer los números comprobados localmente. Una afirmación ambigua se deja sin comprobar. Una contradicción demostrable no debería presentarse junto al cálculo que la desmiente. Mantener los controles de negaciones, hipótesis y ejemplos descartados, sin ejecutar código del repositorio o del modelo.

## Qué explican las respuestas reales guardadas

En [Nexo, revisión 69062b6](gemini-nexo-69062b6.csv), 28 respuestas pasaron el control automático. La revisión de contenido encontró 24 correctas con citas. Los dos errores de servicio se mantienen en el denominador.

| Caso | Qué falló | Qué conviene comprobar |
|---|---|---|
| U04 | Un acumulador inicial de 1 y dos negativos se convirtieron en 4. | Separar los pasos de la reducción y comprobar que 1 + 1 + 0 + 1 da 3. |
| U06 | La respuesta infirió que no se habían ingerido muestras. | Diferenciar la ausencia de observaciones en la consulta del estado real del sistema. |
| V09 | Dio el porcentaje esperado pero omitió que el código devuelve un recuento y qué instante se filtra. | Exigir la salida actual y el campo temporal antes de explicar el indicador. |
| V10 | El mensaje de esa revisión no incluía la regla que exigía `null`. La respuesta eligió cero. | Comprobar la presencia de la decisión antes de atribuirle un valor. En la reconstrucción actual sí se recupera la regla. |

El [control alternado de Transfer](gemini-latencia-transfer-2026-12-14.csv) permite aislar mejor las regresiones. Entre diez aciertos históricos de ingeniería, la 0.1.50 recompilada acertó siete y la rama `7e489c6` acertó nueve. Seis son comunes. La nueva recuperó A01, B02 y B06 y perdió C02. En C02 las dos versiones enviaron implementación, tipo y norma. La antigua envió cinco fragmentos y la nueva tres. La antigua mostró el cálculo actual, 100 × 3 / 3 = 100 %. La nueva afirmó 150 % y luego propuso correctamente 50 %. Mezclar el denominador actual con el de la regla daría precisamente 150 %. El texto no permite confirmar el razonamiento interno.

Conservaría de la respuesta de la 0.1.50 la separación explícita de **operandos actuales y corregidos**, junto con la selección más compacta de la candidata. Revertir la rama completa arriesgaría los tres aciertos recuperados. La prueba no identifica qué cambio de redacción causó cada respuesta.

## El plazo de cinco segundos

De los 24 aciertos de Nexo, ocho llegaron a tiempo. En 15 de los 16 restantes, el primer texto ya tardó cinco segundos o más. V05 fue la única correcta tardía que llegó a emitir texto antes del plazo, a los 4.652 ms. Se guardó a los 5.123 ms. Aun eliminando todo el tiempo posterior al primer texto y manteniendo las respuestas, esa serie solo habría pasado de 8 a 9 aciertos conjuntos.

En ocho de las diez parejas de Transfer, la revisión nueva redujo los tokens de entrada. En cuatro de esas ocho recibió el primer texto antes y en cuatro después. [Los tiempos por fase](latencia-gemini-2026-12-14.md) incluyen red, espera y procesamiento remoto. Los registros no permiten atribuir a una sola causa la diferencia entre ejecuciones. En el [piloto con razonamiento bajo](gemini-transfer-bajo-69062b6.csv) hubo seis respuestas en plazo y cero aciertos. Nueve respuestas incorrectas habían pasado la validación automática.

## Orden de los cambios y criterio de aceptación

1. Aislar el cálculo por función y reconciliar los resultados antes de mostrarlos. Repetir las pruebas de transformaciones, falsedades, contraejemplos y propuestas válidas.
2. Unificar los objetivos de la pregunta y la evidencia que puede orientar cada operación. Comprobar las peticiones mixtas en ambos idiomas y la invariancia al añadir un archivo ajeno. Conservar cada coincidencia previa por identificador, además del total.
3. Probar por separado la simplificación del formato y el cálculo local. En una comparación emparejada, mantener modelo, presupuesto, idioma, fuentes y pregunta constantes. Revisar pérdidas y ganancias caso por caso. Registrar preparación, primer texto, respuesta guardada y estado del servicio.
4. Reservar la evaluación final para dos series inéditas de 30, con corrección independiente. El [criterio de publicación](../src-tauri/tests/fixtures/technical-qa/README.es.md) exige al menos 24/30 en conjunto y 15/18 en ingeniería en **cada serie**, con citas válidas y respuesta completa en menos de cinco segundos. Los borradores, las respuestas parciales y los errores de servicio no puntúan.

## Reproducción sin consumir cuota

Desde la raíz, con las dependencias de [desarrollo para macOS](DEVELOPMENT.md) ya instaladas, el primer comando audita las baterías publicadas. El segundo ejecuta las [pruebas dirigidas](../src-tauri/src/whisperbuddy/providers/technical_audit.rs). Los diagnósticos imprimen qué controles se activan. El éxito del proceso indica que se ejecutaron los controles, sin certificar la calidad del modelo.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/audit_requests.py" --repeat
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored --nocapture)
(cd "$QA" && python3 -B -m unittest discover)
```

El [auditor](../src-tauri/tests/fixtures/technical-qa/audit_requests.py) comprueba las huellas SHA-256 de las baterías, coteja las preguntas y compara las posiciones de los fragmentos. Reconoce las plantillas por frases del mensaje final. Al cambiar las instrucciones hay que revisar esas etiquetas. Las cifras históricas proceden de los CSV enlazados. Esta revisión no envió peticiones nuevas a Gemini.
