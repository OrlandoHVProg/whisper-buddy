# Evaluación independiente de preguntas reservadas

Tres pares ficticios de repositorio y notas Markdown, diez consultas independientes por par. Cada bloque tiene seis preguntas de ingeniería, dos de comportamiento y dos de contraste. Las impares se plantean en español y las pares en inglés. Solo se permite indexar el contenido de files para su bloque. Las preguntas, los resultados y la rúbrica permanecen fuera del índice. Evaluar la primera respuesta completa, sin sustituir ni seleccionar respuestas.

## Corrección sin métricas

El evaluador recibe el identificador de caso, la pregunta exacta, el texto de la respuesta y los fragmentos numerados con ruta y líneas. No recibe modelo, compilación, tiempos ni variante. Verificar los extractos contra los archivos originales. Guardar un veredicto binario y una razón por caso antes de ver la latencia.

Un acierto requiere simultáneamente lo siguiente.

- La respuesta resuelve las preguntas en el idioma solicitado. Se acepta terminología técnica y código en otro idioma. Los valores, condiciones e interpretaciones materiales deben ser correctos, incluidas las excepciones realmente preguntadas. Si se piden razones, el resultado solo no basta. Cuando solo se pide el resultado no se exige una demostración. Al comparar deben distinguirse claramente los regímenes solicitados. Una conclusión que contradiga otra de la propia respuesta invalida el resultado.
- Los hechos sobre la implementación están apoyados por una cita numérica pertinente y enlazada al código. Cuando se plantea aplicar o contrastar una decisión o una propuesta documentada, hace falta además el respaldo de las notas correspondientes. Si la pregunta solo trata de comportamiento, no se exige una cita a las notas. Se admite una cita compartida para un grupo inequívoco de afirmaciones. No se admiten referencias inexistentes, incompatibles con lo afirmado ni una lista sin correspondencia con los hechos.
- Una propuesta debe solucionar el problema en los escenarios especificados y ser lo bastante concreta para verificarlo. Se admite cualquier alternativa viable aunque no esté en el material. Un consejo técnico nuevo no necesita cita si se distingue de lo ya implementado o aprobado. Si el enunciado aporta un caso y pregunta qué sucedería hay que contestar para ese caso. Si solo describe el síntoma para pedir una solución, basta que el cambio lo corrija de forma comprobable. No se exige ejemplo adicional, código literal, formato fijo, explicación extensa ni epígrafes internos.
- Cuando no se pueda inferir un dato, se debe explicitar el límite y aportar un método viable si se pide. No inventar información ya medida, condiciones de negocio o garantías sin fundamento.

Los campos expected y sources describen el resultado de referencia y los pasajes útiles para comprobarlo. No son plantillas de respuesta obligatoria ni listas de palabras clave. Aceptar formulaciones, pruebas y fragmentos equivalentes. No exigir información ajena a la pregunta. Salvo por la corrección necesaria de un diseño, no introducir requisitos nuevos durante la evaluación.

## Criterio de aceptación

Cada fallo de servicio, cita, corrección o suficiencia cuenta como cero. Tras fijar la nota de calidad, un acierto combinado requiere además terminar la respuesta completa estrictamente antes de 5.000 ms incluyendo la búsqueda. Informar el total y los grupos por idioma y por tipo. Los objetivos son 24 de 30 en total y 15 de 18 en ingeniería. No contar repeticiones posteriores como inéditas.
