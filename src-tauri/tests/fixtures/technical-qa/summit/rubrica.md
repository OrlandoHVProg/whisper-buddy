# Evaluación de preguntas reservadas

La muestra consta de tres carpetas Git ficticias y tres colecciones Markdown. Para cada pareja se formulan diez preguntas distintas, seis de ingeniería, dos de comportamiento y dos de contraste. Las impares se preguntan en español y las pares en inglés. Cada consulta debe resolverse por sí sola. La unidad de evaluación es la primera respuesta completa, aunque sea incorrecta o falle la llamada.

## Separación de datos

Solo se indexan los archivos de `files` de un dominio a la vez. Enviar al asistente exclusivamente la pregunta correspondiente por la vía normal de la app. Dejar fuera del índice la presente guía, los JSON, las rúbricas y las respuestas anteriores. Cada caso contiene un criterio semántico `expected` y referencias mínimas mediante `sources`. Las claves y los términos literales solo sirven al evaluador.

## Puntuación ciega

Para puntuar hacen falta el identificador de caso, la respuesta completa y sus citas numeradas con ruta, líneas y contenido. Ocultar latencias, compilación, proveedor y variante hasta emitir el dictamen independiente. Conservar razón breve del fallo y evidencia que lo decide.

Se asigna un acierto únicamente si se cumplen todos estos requisitos.

- Se responde a cada parte relevante de la pregunta en el idioma pedido. Se admiten formulaciones, nombres y soluciones equivalentes. En cálculos se exigen los valores correctos, las unidades que desambiguan el resultado y la condición que explica el caso. Las afirmaciones materiales añadidas no pueden ser falsas.
- Las afirmaciones centrales sobre el comportamiento actual deben quedar respaldadas por una o más citas de código en la respuesta. Los acuerdos y propuestas citados requieren evidencia de las notas correspondientes. Cada número usado como cita debe conducir a un fragmento real de origen que respalde lo que se afirma. Se admite una cita compartida para un grupo claramente identificado de resultados que emanan del mismo pasaje. Se admite evidencia equivalente aunque no contenga el ancla literal. Una lista de fuentes sin relación identificable con los hechos o una conclusión sin fundamento no basta.
- Una solución propia puede ir más allá de las fuentes mientras distinga la recomendación de los hechos, explique cómo aplicarla y sea suficiente ante los casos del enunciado. Si el usuario da un caso concreto hay que resolverlo, salvo que lo describa como el síntoma ya conocido. Una muestra o prueba explícita se exige cuando se pide. En los demás casos basta una regla verificable que distinga el resultado correcto de un arreglo parcial. No se penaliza omitir apartados, el literal del marcador interno del proveedor, código de ejemplo u opciones no pedidas.
- Si no hay datos para una cifra se debe admitir el límite y aportar un método viable cuando se pregunta cómo estimarla. Atribuir una regla aprobada únicamente al código, dar por aprobada una propuesta o inventar datos empíricos invalida la respuesta.

La etiqueta final de calidad es binaria. En el desglose se indica si fallaron las citas, el resultado, el diseño o la suficiencia de la explicación. No dar crédito parcial en el total. La latencia se incorpora después de cerrar esta puntuación. Un acierto combinado requiere además un tiempo total estrictamente menor de 5000 ms, incluida recuperación y final de respuesta. Un fallo de servicio suma cero. No se sustituyen respuestas mediante reintentos. Objetivo de 24 sobre 30 y 15 sobre 18 de ingeniería. Registrar también los grupos por idioma, comportamiento y contraste. El conjunto pierde la condición de inédito tras su primera ejecución.

## Protocolo de la serie summit

Los tres dominios y sus criterios se congelan antes de la primera medición. La serie combina ejecución directa, dependencias entre archivos, requisitos en otro idioma, borradores y datos ausentes. La respuesta a una pregunta de medición debe identificar el dato ausente, citar el comportamiento actual y presentar el método solicitado. En una comparación con una propuesta debe diferenciarla de la decisión vigente y citar ambas si se le pregunta por las dos.

Registrar por separado los aciertos de I05, T06 y E10, que incluyen una cifra imposible de deducir de las fuentes disponibles. Un aviso genérico sin respuesta ni evidencia vale cero. En los casos con llamadas entre archivos se necesitan pruebas tanto de la operación invocada como de su aplicación al caso. El criterio es semántico y permite citas equivalentes que demuestren ambas cosas.

Para que una respuesta correcta puntúe en la métrica conjunta, tanto el reloj interno de la aplicación como el tiempo entre Enviar y el guardado deben ser inferiores a 5000 ms. El primer texto del proveedor no es la respuesta completa. Los reintentos internos consumen presupuesto y no reinician el reloj. Un fallo terminal del proveedor vale cero. Ante una interrupción de la serie solo se permiten las preguntas aún no enviadas. Los casos pendientes conservan su condición y una serie incompleta no puede superar el control.
