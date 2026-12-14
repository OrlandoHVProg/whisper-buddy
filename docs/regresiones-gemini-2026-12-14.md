# Por qué bajaron los aciertos con Gemini

2026-12-14 · Gemini 3.1 Flash-Lite · [Resultados reales por serie](validacion-ingenieria-gemini-2026-12-14.md) · [1.680 peticiones reconstruidas localmente](gemini-regresiones-locales-2026-12-14.csv)

La 0.1.59 obtuvo **14/30** en Atlas y la 0.1.65 obtuvo **5/30** en Iris. Un acierto exige una respuesta correcta, con citas que respalden lo que dice, terminada y guardada en menos de cinco segundos. **La versión instalada 0.1.66 aún carece de una medición equivalente con el servicio.** En cada tanda real cambiaron tanto la versión como las preguntas. Para saber cómo afecta el código de la app a la entrada de Gemini, repetimos las mismas 210 preguntas de esas siete tandas en las ocho versiones, sin red.

## El error que ilustra la diferencia

En [Iris A01](../src-tauri/tests/fixtures/technical-qa/iris/c.json), las ocho versiones incluyen las seis referencias que pide la rúbrica y solicitan una solución de ingeniería. En la [respuesta real de la 0.1.65](gemini-iris-0.1.65.csv), Gemini atribuyó al programa el comportamiento que tendría después de corregirlo.

| Entrada | Qué devuelve el código original | Qué debe devolver con el arreglo |
|---|---|---|
| `B4` | `D7` | `D7` |
| `$B4` | `$D7` | `$B7` |
| `B$4` | `D$7` | `D$4` |
| `$B$4` | `$D$7` | `$B$4` |

El original conserva los signos y suma ambos desplazamientos. La corrección condiciona cada suma a la ausencia del signo correspondiente. La prueba propuesta con `B2` tampoco respetaba la petición de fijar un eje. Un ejemplo válido sería `trasladar("$C6", -1, -2) → "$C4"`. La búsqueda tardó 16 ms. El primer fragmento llegó en 3.978 ms y la respuesta se guardó en 5.445 ms. Acelerarla habría dejado intactos los dos errores.

## Dónde se perdieron los nueve aciertos

Cada fila suma 30. Una respuesta guardada que falla por contenido o citas se cuenta como error aunque también haya llegado tarde. La columna de tardías solo contiene respuestas que superaron la revisión. Los rechazos son avisos del verificador local por citas incrustadas o grupos numéricos ambiguos. No sabemos cuántos habrían sido respuestas útiles.

| Versión | Serie | Aciertos | Correctas tardías | Errores de contenido o citas | Rechazos | Fallos de servicio |
|---|---|---:|---:|---:|---:|---:|
| 0.1.59 | Atlas | 14 | 2 | 14 | 0 | 0 |
| 0.1.60 | Boreal | 11 | 3 | 11 | 5 | 0 |
| 0.1.61 | Delta | 10 | 6 | 12 | 2 | 0 |
| 0.1.62 | Estela | 11 | 0 | 18 | 1 | 0 |
| 0.1.63 | Faro | 12 | 1 | 9 | 8 | 0 |
| 0.1.64 | Hiedra | 4 | 2 | 20 | 0 | 4 |
| 0.1.65 | Iris | 5 | 6 | 14 | 3 | 2 |
| **Total** | | **67** | **20** | **98** | **19** | **6** |

Atlas e Iris tienen 14 errores revisados cada una, sobre 30 y 25 respuestas evaluables respectivamente. Iris suma cuatro tardías adicionales, tres rechazos y dos fallos del servicio. Este reparto describe el resultado observado. Los casos tienen distinta dificultad y el servicio puede variar entre envíos.

- **Ingeniería.** La 0.1.61 acertó 10/18 con citas frente a 7/18 en la 0.1.59. Ambas llegaron a tiempo en 6/18. En la 0.1.62 con `MINIMAL` hubo 29/30 resultados en plazo y apenas 11/30 aciertos globales. La 0.1.63 tuvo la menor mediana de guardado, 2.263 ms, y el mayor número de rechazos.
- **Tiempo.** En diez de las 20 correctas tardías el primer fragmento ya llegó tarde. En nueve se cruzó el límite al terminar la respuesta y en una al observar el guardado. La mediana de la búsqueda local en las respuestas aceptadas por el verificador varió entre 13 y 18 ms según la tanda. En Iris con `MEDIUM`, seis respuestas correctas excedieron el tiempo. La 0.1.66 volvió a `LOW`. La diferencia entre series no permite estimar el efecto aislado de este parámetro.
- **Dificultad.** La mediana de referencias mínimas por pregunta pasó de dos en Atlas a cinco en Iris. Con una a tres se alcanzó el objetivo en 45/104 casos. Con cuatro o cinco fueron 22/86 y con seis a ocho, 0/20. Las referencias son fragmentos exigidos por la rúbrica y pueden compartir archivo. También cambiaron los proyectos, las restricciones y la longitud de las preguntas.
- **Fallos repetidos.** En Atlas A04 e Iris Z05 hubo cálculos correctos apoyados en una cita ajena a la operación. En Atlas B10 la propuesta alteraba el arreglo que debía conservar y en Iris A09 el modelo dio por corregida una escritura parcial que el programa todavía hacía. Ya había fallos de este tipo en la 0.1.59.

## El mismo conjunto en ocho versiones

Para cada combinación de versión y pregunta se inspeccionó el JSON listo para enviar. Una pregunta cuenta como completa cuando aparecen todos los fragmentos mínimos en sus archivos y cada fragmento cabe en un pasaje citable. La ruta se determina por la presencia de `proposal` en el esquema de respuesta. Se esperan 126 propuestas y 84 explicaciones. La última columna mide la mediana del cuerpo completo en bytes.

| Versión | Revisión | Fragmentos de 756 | Completas de 210 | Ruta correcta de 210 | Ambos controles | Bytes |
|---|---|---:|---:|---:|---:|---:|
| 0.1.59 | `96e8d30` | 741 | 200 | 192 | 183 | 4.450 |
| 0.1.60 | `3ef96e9` | 745 | 204 | 194 | 189 | 3.957,5 |
| 0.1.61 | `d947caf` | 743 | 203 | 196 | 190 | 3.555 |
| 0.1.62 | `e0eb93d` | 743 | 203 | 197 | 191 | 3.718 |
| 0.1.63 | `c7ffd42` | 747 | 206 | 200 | 197 | 3.129 |
| 0.1.64 | `0aeee32` | 747 | 206 | 201 | 198 | 3.003,5 |
| 0.1.65 | `47d0671` | 753 | 209 | 206 | 205 | 3.107,5 |
| 0.1.66 | `416dafc` | 756 | 210 | 210 | 210 | 3.111 |

**Una regresión quedó oculta en el total.** De la 0.1.60 a la 0.1.61 subieron de 189 a 190 las preguntas que pasaban ambos controles. Al mismo tiempo, en [Estela M06](../src-tauri/tests/fixtures/technical-qa/estela/a.json) dejaron de llegar los dos fragmentos de `clean/grid.ts` que explican la inversión de las columnas. La selección de la 0.1.61 daba preferencia a la función nombrada. En la [prueba real de la 0.1.62](gemini-estela-0.1.62.csv), Gemini citó la importación y falló el cálculo. La 0.1.63 recuperó la implementación y las versiones posteriores la conservaron.

En las 30 preguntas de Iris, la 0.1.59 habría pasado ambos controles locales en 23 casos, la 0.1.65 en 25 y la 0.1.66 en 30. En Atlas pasaron 27, 30 y 30 respectivamente. Entre los extremos, el total de bytes de las 210 solicitudes se redujo un 27,9 %. Los extractos de archivos fuera del mínimo de la rúbrica pasaron de 602/1.090 a 103/610. Algunos pueden aportar pruebas equivalentes. El tamaño y la cobertura no garantizan la calidad de la respuesta.

## Qué hacer con la evidencia

Al cruzar cada envío real con la reconstrucción de su propia versión, **190 de 210** tenían tanto la ruta esperada como todas las referencias mínimas. De esos 190 pasaron 66, hubo 81 errores de contenido o citas, 19 aciertos tardíos, 19 rechazos y cinco fallos de servicio. Incluso convirtiendo en aciertos los 20 casos con problemas de entrada, sin tocar los demás, se llegaría a 86/210. Es una cuenta sobre estos registros, no una predicción. Entre las 14 solicitudes de ingeniería enviadas como explicación solo pasó una.

Conviene mantener la selección de fuentes de la 0.1.66 y aislar las instrucciones que se perdieron. La [preparación de la petición](../src-tauri/src/whisperbuddy/providers/code_answer.rs) de la 0.1.59 exigía seguir los ejemplos en orden, citar la función y sus auxiliares, descartar una importación como prueba, distinguir borradores de reglas vigentes y evitar repetir resultados. La 0.1.61 mantuvo buena parte de esas indicaciones y añadió un límite orientativo de palabras. La 0.1.66 conserva indicaciones sobre auxiliares y vigencia en el esquema, marca importaciones y pide simular primero el código. Desaparecieron varias advertencias explícitas del mensaje de sistema. En 42 preguntas de ingeniería la 0.1.66 exige seis campos de primer nivel. La 0.1.59 exigía como máximo cinco. El cambio puede afectar a la generación y aún falta medirlo por separado.

1. Comparar dos configuraciones sobre las mismas 30 preguntas con el mismo modelo, `LOW` y la misma evidencia. Alternar el orden de envío y ocultar la variante a quien puntúe. Cambiar primero solo la instrucción que separa resultado original y corregido para cada entrada. Evaluar la brevedad y el respaldo de cada afirmación en pruebas separadas.
2. Revisar por identificador los aciertos perdidos, el tiempo, las rutas y los rechazos aunque mejore el total. Una pérdida puntual puede deberse a variación del servicio. Confirmarla antes de atribuirla al código. Conservar los fallos de servicio en el denominador y detener los envíos si falta margen de cuota.
3. Reservar dos series nuevas con proyectos distintos para medir el objetivo después de fijar la configuración. Se requieren **24/30 en total y 15/18 en ingeniería en cada serie**. Toda repetición de preguntas conocidas queda fuera de esa validación.

## Cómo auditar la comparación

Se usaron los archivos de cada revisión con el mismo [ensayo de peticiones](../src-tauri/src/whisperbuddy/local_context/technical_coverage.rs) de `416dafc` y las siete series sintéticas congeladas. Para la 0.1.59 se usó el auxiliar de prueba de proveedores de `9857eed`. Solo se instrumentaron pruebas para contar elementos en el JSON. En los 210 casos con un envío real coincidieron los tamaños de cuerpo, sistema, esquema y contexto, la cantidad de fuentes y pasajes, el nivel de razonamiento y la ruta. Estos metadatos no permiten demostrar identidad textual. Los dictámenes y los tiempos provienen de los CSV de las siete tandas originales.

En el CSV local se cruza por `revision`, `suite` y `case`. `sys`, `schema`, `ctx` y `body_bytes` son bytes. `sources` cuenta extractos, `other` los de archivos fuera del mínimo, `keys` los pasajes citables y `required` los campos obligatorios de primer nivel. `anchors` sigue el orden de la rúbrica. Un `1` indica presencia en un solo pasaje, `+` en varios y `-` ausencia. `complete` exige todos los fragmentos, `single` exige además un pasaje por fragmento y `matches` comprueba el tipo de respuesta.

Los [comandos de validación](../src-tauri/tests/fixtures/technical-qa/README.es.md#detectar-regresiones) permiten repetir el control local y comparar CSV sin consumir cuota. Las 1.680 reconstrucciones son comprobaciones de entrada. Las únicas respuestas puntuadas aquí son las 210 originales.

El nuevo control local pasó en la 0.1.66. Ejecutado sobre el código de la 0.1.61, detectó exactamente las 20 preguntas con pérdidas de evidencia o una ruta incorrecta respecto a la 0.1.66, incluida Estela M06. El comparador rechazó la comparación directa de Atlas contra Iris como prueba por pregunta y mantuvo sin confirmar el objetivo sostenido al evaluar las siete series reales.
