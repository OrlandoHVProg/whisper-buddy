# Por qué fallan las soluciones de ingeniería y cómo comprobar una mejora

2026-12-15 · WhisperBuddy · Aplicación local `90b4199` · Investigación y diagnóstico sin consultas nuevas a Gemini

**La primera mejora que probaría es conservar la operación que pide el usuario y el símbolo al que se refiere hasta el mensaje final.** Hemos reproducido dos maneras de inducir errores antes del envío. En un caso pedimos al modelo que se abstenga de proponer una modificación. En otro le señalamos una función distinta como protagonista. Los dos problemas pueden coexistir con una recuperación perfecta de los fragmentos.

## Cuántos fallos hay que corregir

Recuento de las filas `task=solution` de [Brisa](gemini-brisa-c03c751.csv) y [Cauce](gemini-cauce-c03c751.csv). Son respuestas reales de Gemini 3.1 Flash-Lite con `c03c751`, una revisión anterior. Las pruebas nuevas de este documento analizan los mensajes de la revisión 34. No hay una nueva puntuación remota de esa revisión.

| Resultado de ingeniería | Brisa | Cauce | Total |
|---|---:|---:|---:|
| Correcta con citas y guardada en menos de 5 s | 9 | 9 | 18 |
| Correcta con citas, tarde | 0 | 1 | 1 |
| Admitida por el verificador, incorrecta según la rúbrica | 5 | 5 | 10 |
| Rechazo automático | 3 | 3 | 6 |
| Solo nota, sin implementación citada | 1 | 0 | 1 |
| Total | 18 | 18 | 36 |

34 de 36 llegaron a tiempo. Eliminar toda la espera solo habría elevado el resultado conjunto de 18 a 19. De las diez respuestas incorrectas aceptadas, cinco corresponden a mediciones sin registros y las otras cinco a mutación, complejidad, implementación incompleta o precisión numérica. En las seis mediciones se acertó una. Cinco rechazos indicaron falta de referencia válida a la implementación y uno una agrupación numérica ambigua. El diagnóstico de rechazo no demuestra que la solución descartada fuera correcta.

Faltaron seis aciertos de ingeniería por serie para alcanzar 15/18. En Brisa también faltaron ocho aciertos globales para 24/30. Si solo se recuperaran los seis de ingeniería, Brisa quedaría en 22/30. Hay que conservar y mejorar también la lectura y el contraste.

La [serie Transfer de la rama 0.1.50](gemini-0.1.50.csv) alcanzó 20/30 en total, con 10/18 en ingeniería. General consiguió 14/18 correctas con citas, de las que seis cumplieron además el tiempo. Son proyectos y relojes distintos. Los [ensayos emparejados de latencia](latencia-gemini-2026-12-14.md) explican por qué no cabe atribuir toda la diferencia a una versión.

## Qué recibe el modelo hoy

Repetimos sin red la búsqueda, selección y serialización de las dos baterías. Dos ejemplos muestran por qué hay que revisar el mensaje completo.

- **[Brisa B01](../src-tauri/tests/fixtures/technical-qa/brisa/b.json).** La consulta pide aplicar la norma en una sola pasada y comprobar los resultados. La etiqueta general es `engineering`, pero la instrucción final dice `Do not prescribe a patch or claim execution`. El [detector de objetivos](../src-tauri/src/whisperbuddy/providers/flash_code/objectives.rs#L84) reconoce determinados pedidos de cambio y la verificación. Si solo queda la verificación, el [generador](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L1128) prohíbe proponer el cambio. Además, el [control de complejidad](../src-tauri/src/whisperbuddy/providers/flash_code.rs#L646) reconoce «una pasada» y pierde «una sola pasada».
- **[Cauce C02](../src-tauri/tests/fixtures/technical-qa/cauce/c.json).** Se pide explicar `ballot` y medir la participación con un padrón vacío, «empty roll». Hay otra función llamada `roll`. El mensaje reconstruido contiene `ballot.ts`, pero `named_code` señala `roll.ts` e incluye su política. La [selección de la función](../src-tauri/src/whisperbuddy/memory/technical/selection.rs#L301) da peso a las menciones y al solapamiento. La [guía](../src-tauri/src/whisperbuddy/memory/technical.rs#L153) se construye a partir del primer candidato. No hay que descartar la implementación buena para inducir una respuesta equivocada.

Las respuestas anteriores muestran síntomas compatibles con estos dos problemas. Solo un ensayo emparejado con Gemini puede establecer cuántos errores se corrigen al cambiar las pistas.

### Prueba de sensibilidad

Creamos tres proyectos sintéticos, cada uno con cuatro peticiones de implementación, dos mediciones y cuatro controles de lectura o contraste. Repetimos las mismas plantillas con otros identificadores. En cada proyecto hay términos de uso común que también nombran funciones. Comparamos tres redacciones en las configuraciones de Gemini 3.1 y 3.5 Flash-Lite. Las 180 capturas son **30 casos × 3 variantes × 2 configuraciones**. No son 180 preguntas independientes ni respuestas de Gemini.

| Comprobación por configuración | Natural | Verbo explícito o archivo | Símbolo delimitado y variante corta |
|---|---:|---:|---:|
| Fragmentos de referencia presentes | 54/54 | 54/54 | 54/54 |
| Solicitudes de algoritmo que piden una solución en el mensaje | 0/12 | 12/12 | 12/12 |
| Instrucción adicional de justificar el coste | 0/12 | 9/12 | 12/12 |
| Mediciones cuya guía identifica solo la función pedida | 1/6 | 6/6 | 6/6 |
| Controles que siguen siendo lecturas o contrastes | 12/12 | 12/12 | 12/12 |

En las peticiones de algoritmo solo se sustituyó el verbo inicial de la segunda frase por «implementa» o «implement». La tercera variante acortó «una sola pasada» a «una pasada». En las mediciones se comparó el nombre simple con el nombre de archivo y con el símbolo entre acentos graves. Los controles no se tocaron. Las dos configuraciones produjeron las mismas clasificaciones y pistas registradas. En lenguaje natural, nueve peticiones de algoritmo llegaron a la plantilla de pruebas y tres a la de lectura. El texto original de la pregunta sigue presente en todos los casos.

Las peticiones se eligieron para detectar sensibilidad, no para estimar la frecuencia del fallo. «Aplica» también puede pedir calcular una política sin modificar nada. La prueba interpreta como pedido de algoritmo la combinación con una restricción de implementación. Conviene contrastar esa interpretación con personas que no hayan escrito la batería. [Resultados por caso con la pregunta exacta](diagnostico-objetivos-gemini-2026-12-15.csv).

## Qué aprovechan otros sistemas

| Evidencia pública | Aplicación a WhisperBuddy |
|---|---|
| [Google Cloud sobre 3.5 Flash-Lite](https://docs.cloud.google.com/gemini/platform/models/guides/gemini-3-5-flash-lite) recomienda `MEDIUM` para programación acotada y `HIGH` para razonamiento complejo. [DeepMind](https://storage.googleapis.com/deepmind-media/gemini/gemini_3-5_flash-lite_model_evaluation.pdf) usa por defecto razonamiento alto y un entorno interno de Antigravity para SWE-Bench Pro. | El punto de partida para ingeniería breve es `MEDIUM`, ya usado en la [ruta compacta estándar](../src-tauri/src/whisperbuddy/providers.rs#L1981). Comparar `HIGH` en una prueba separada. No asumir el mismo resultado con una sola respuesta citada de cinco segundos. |
| [ParakeetAI, sección «Which AI model does ParakeetAI use?»](https://www.parakeet-ai.com/) declara 3.5 Flash-Lite por defecto. Para mensajes con capturas, fotos o PDF describe el uso de 3.6 Flash u otros modelos en pruebas. | Comparar texto con texto. No hemos encontrado una evaluación pública equivalente de ParakeetAI con nuestras preguntas, citas por archivo y plazo de guardado, ni su mensaje de sistema. |
| [Gemini CLI](https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/prompts/snippets.ts) combina planificación, cambios y verificación con herramientas. [Google Research](https://research.google/blog/ml-enhanced-code-completion-improves-developer-productivity/) reutiliza árboles sintácticos para filtrar fallos de completado. | Preparar declaraciones, tipos y dependencias locales con antelación. Verificar los resultados compatibles con la gramática local. Una comprobación sintáctica no demuestra que el algoritmo respete la política. |
| [Aider](https://aider.chat/2024/09/26/architect.html) separa la resolución del problema de la edición. Sus [evaluaciones](https://aider.chat/docs/benchmarks.html) distinguen el primer intento de un segundo intento tras recibir errores de las pruebas. | Dejar que Gemini proponga la solución y que Rust resuelva el formato, las citas y los cálculos deterministas. Evitar una segunda petición obligatoria en el camino de respuesta en directo. |
| [Google sobre ejemplos y estructura](https://aistudio.google.com/docs/prompting-strategies) aconseja instrucciones directas y ejemplos coherentes. Su [guía de salidas estructuradas](https://aistudio.google.com/docs/structured-output) exige validar los valores. [ALCE](https://aclanthology.org/2023.emnlp-main.398/) distingue la calidad de la cita de la corrección del contenido. | Probar un ejemplo breve de cada tipo de tarea en lugar de acumular más reglas. Comprobar qué afirmación respalda cada referencia y separar los hechos del código de la propuesta. |

La búsqueda reciente en GitHub y Hacker News no aportó otra medición equiparable. Un [caso del foro de Google](https://discuss.ai.google.dev/t/gemini-3-1-flash-lite-is-very-slow-and-inconsistent/143754) muestra variabilidad en clasificación con una versión preliminar de 3.1. Sirve para diseñar repeticiones, no para explicar los tiempos de esta app.

## Cambios que probaría, por orden

**1. Conservar la petición completa.** Representar por separado el símbolo, las entradas, la operación solicitada, las restricciones y la comprobación. Si el usuario pide una sola pasada, esa condición debe llegar tanto a la propuesta como a su prueba. «Tiempo lineal» permite más de una pasada. «Una pasada» restringe además el número de recorridos. Reservar la plantilla de pruebas exclusiva para los pedidos que solo piden pruebas. Si sigue habiendo duda, explicar cómo aplicar la norma sin afirmar que se editó el repositorio.

**2. Elegir la función por su papel en la frase.** Combinar llamadas explícitas, nombres de archivo, declaraciones y el objeto de verbos como «explica», «devuelve» o «trace». Separar menciones en excepciones y condiciones de datos. Aplicar esa información al orden interno y a la guía sin reescribir lo dicho por el usuario. En empates, conservar las posibles fuentes y omitir la pista dudosa. No hacer depender la precisión de que alguien dicte comillas o extensiones.

**3. Resolver los hechos verificables antes de redactar.** Para el subconjunto admitido, calcular salida, mutación y pasos entre llamador y auxiliar. Cuando el código no sea compatible, dejarlo explícitamente sin evaluar. Pedir a Gemini un único cambio general y los resultados esperados que falten. En mediciones separar valor observado, definición, instante, intervalo, población, exclusiones, fórmula y base vacía. Una regla documentada puede conocerse aunque no haya observaciones. Evitar ejecutar el repositorio o el texto generado.

**4. Validar por afirmación y presentar en el cliente.** Ensayar un formato pequeño con referencias separadas de los valores. Solo se puede mostrar un hecho del programa con un pasaje de implementación relevante. Las normas van con su propia evidencia. Una cita de la norma no valida un algoritmo nuevo. Comparar conjuntos de entradas, orden, valores, mutaciones y límites. No llamar «correcta» a una respuesta porque se pudo deserializar o porque contiene un número de cita. No levantar los controles de referencias para aumentar la puntuación.

### Ejemplo de lo que debería llegar al modelo

Ejemplo ilustrativo para el diseño del mensaje. La aplicación conserva las fuentes autorizadas y la pregunta literal. El ejemplo no forma parte del conjunto de validación.

```text
Objetivo: explicar la salida actual y proponer un cambio verificable.
Función solicitada: cobro. Implementación [1]. Tarifa vigente [2].
Entradas ordenadas: 0, 4 y 5. Restricción: conservar la firma.
Resultado actual comprobado localmente: 0, 1 y 1.
Resuelve la diferencia entre implementación y tarifa. Indica una regla general.
Comprueba las tres entradas y separa la propuesta de los hechos citados.

[1] export function cobro(x:number){ return Math.floor(x/4); }
[2] Se cobra una unidad por cada bloque de cuatro iniciado. Sin uso, coste cero.
Pregunta: ¿Cuánto cobra hoy y cómo harías que cumpla la tarifa sin cambiar la firma?
```

El cliente podría presentar «Hoy cobra 0, 1 y 1 [1]. El bloque iniciado cuenta [2]. Propongo `Math.ceil(x / 4)` para entradas no negativas. La verificación da 0, 1 y 2». El cálculo debe proceder del verificador cuando la expresión sea compatible, nunca de las soluciones de la batería.

## Cómo decidir si realmente mejora

1. **Sin red.** Mantener las 810 preguntas de cobertura, medir además el objetivo efectivo, la función señalada y las restricciones que llegan al mensaje. Exigir que sigan pasando los controles negativos. Añadir paráfrasis y proyectos distintos antes de modificar el detector.
2. **Desarrollo emparejado.** Con cuota suficiente, elegir de antemano 12 preguntas de desarrollo repartidas entre mediciones, colecciones, auxiliares y límites. Comparar la base y el cambio en la misma versión de 3.5 Flash-Lite con `MEDIUM`. Alternar el orden, sin caché de respuestas ni reintentos, con un máximo de 24 solicitudes. Registrar aciertos conservados, recuperados y perdidos por identificador. No atribuir el efecto a una única causa si el cambio incluye varias intervenciones.
3. **Comparaciones separadas.** Solo si la primera mejora se sostiene, probar el ejemplo breve y después el formato por campos, una variable cada vez. Para comparar razonamiento, fijar también el mensaje. Medir primer texto, respuesta guardada, rechazos, errores de servicio y acierto con citas. Los fallos no desaparecen del denominador.
4. **Confirmación.** Congelar el código y dos baterías nuevas de 30, con revisión independiente. El mínimo por batería sigue siendo 24/30 en conjunto y 15/18 en ingeniería. Conservar el reloj desde la acción del usuario hasta el guardado. Los análisis de desarrollo y las repeticiones no cuentan aquí.

### Reproducción del diagnóstico local

Desde la raíz, con las dependencias de desarrollo de macOS. El ensayo crea temporalmente una batería sintética dentro del directorio de pruebas. Ejecutarlo por separado de la auditoría general. El CSV solo contiene preguntas ficticias, nombres de archivos sintéticos y señales de la petición. El detector de plantillas se basa en el texto que genera la revisión 34 y habrá que revisarlo si cambia ese texto.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
QA=src-tauri/tests/fixtures/technical-qa
python3 -B "$QA/diagnose_objectives.py" > /tmp/whisperbuddy-objectives.csv
python3 -B "$QA/prepare.py" --check
(cd "$QA" && python3 -B -m unittest discover)
```
