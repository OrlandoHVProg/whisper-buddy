# Cambios de WhisperBuddy

## [0.1.82](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.82) · 2027-01-02

[Informe técnico](docs/validacion-mac-0.1.82.md) · [Technical report](docs/validacion-mac-0.1.82.en.md) · [Comparar con la 0.1.81](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.81...v0.1.82)

- **Preguntas sobre tus notas.** Cuando una pregunta escrita se responde con tus notas, Gemini Flash razona antes de contestar, como ya hacía con el código. También si combina las notas con lo que se dijo en la reunión. La respuesta puede tardar unos segundos más.
- **Tú decides antes de una entrevista.** Si autorizas a Gemini Flash notas o una conversación anterior, la app te pregunta al preparar la entrevista si puede leerlas enteras o solo extractos. Ninguna respuesta viene marcada y puedes cambiarla después.
- **«Ignora las notas».** Si lo pides en una pregunta escrita, la respuesta no usa tus notas, sea breve o detallada. Solo se mantienen las que elijas para esa pregunta.
- **Respuestas sin citas.** Una respuesta terminada sobre código o notas que no cita ninguna fuente se muestra con un aviso para que la contrastes.

Antes de actualizar, cierra la app y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Tus reuniones y el índice de fuentes locales no cambian de formato.

## [0.1.81](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.81) · 2026-12-26

[Informe técnico](docs/validacion-mac-0.1.81.md) · [Technical report](docs/validacion-mac-0.1.81.en.md) · [Comparar con la 0.1.80](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.80...v0.1.81)

- **Conversación anterior.** Si una entrevista continúa una conversación anterior, Gemini aparta también lo que la otra persona pregunta o comenta justo antes o después de algo que es solo para ti. Con **Leer las notas antes de empezar** lee esa conversación por adelantado.
- **Notas en un repositorio.** En una entrevista, los textos de un repositorio, como un README o una carpeta de notas, pasan por la misma lectura que tus notas en cuanto una respuesta los usa. Lo que ocultas en una vale también para su copia.
- **Archivos que dejas fuera.** Un archivo que excluyes en **Archivos consultados** sigue fuera aunque el repositorio escriba su nombre de otra forma.

Antes de actualizar, cierra la app y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Tus reuniones y el índice de fuentes locales no cambian de formato.

## [0.1.80](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.80) · 2026-12-25

[Informe técnico](docs/validacion-mac-0.1.80.md) · [Technical report](docs/validacion-mac-0.1.80.en.md) · [Comparar con la 0.1.79](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.79...v0.1.80)

- **Archivos completos.** Un permiso nuevo para cada carpeta de notas o repositorio. Con él, Gemini Flash puede leer archivos enteros además de extractos, y mejoran las respuestas sobre tu código y tus notas. Viene desactivado. Si ya permitías el envío a la nube de alguna fuente, la app te pregunta una vez cuáles pueden usarlo.
- **Notas.** Una pregunta sobre un repositorio grande tiene en cuenta también las notas relacionadas. Si la respuesta se apoya solo en tus notas, lo indica.
- **Describir el código.** La búsqueda funciona mejor cuando explicas lo que hace una función sin decir su nombre.
- **Respuestas largas.** Estándar dispone de más espacio para las explicaciones extensas.
- **Repositorios al día.** Después de un commit, el índice conserva lo que ya tenía de los archivos que siguen igual y gasta mucho menos procesador. Corrige también un error por el que un repositorio podía dejar de actualizarse.

Antes de actualizar, cierra la app y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Tus reuniones no cambian de formato. El índice de fuentes locales pasa al esquema 4 y la 0.1.79 ya no puede abrirlo.

## [0.1.79](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.79) · 2026-12-24

[Informe técnico](docs/validacion-mac-0.1.79.md) · [Technical report](docs/validacion-mac-0.1.79.en.md) · [Comparar con la 0.1.78](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.78...v0.1.79)

- **Entrevistas.** Tus notas de preparación pueden mezclar lo que quieres decir con lo que es solo para ti. El asistente lo separa antes de responder.
- **Lo que no se va a contar.** Una pantalla nueva en **Fuentes y adjuntos** enseña tus notas por frases, con lo que se ha apartado. Puedes ocultar o volver a contar cualquier parte.
- **Modelo que lee las notas.** Se elige aparte del que responde: Gemini 3.5 Flash-Lite o Gemini 4 Hydrogen.
- **Leer las notas antes de empezar.** Con esta opción, el asistente tiene en cuenta enteras la conversación anterior y tus carpetas de notas, no solo extractos.
- **Documentos largos.** Una entrevista admite unas 140 páginas enteras. En conjuntos mayores se añaden las más cercanas a la pregunta, también si están en otro idioma.

Antes de actualizar, cierra la app y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Al abrir por primera vez, el historial pasa al esquema 16 y la 0.1.78 ya no puede abrirlo.

## [0.1.78](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.78) · 2026-12-20

[Informe técnico](docs/validacion-mac-0.1.78.md) · [Technical report](docs/validacion-mac-0.1.78.en.md) · [Comparar con la 0.1.77](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.77...v0.1.78)

- **Entrevistas.** Las respuestas aprovechan mejor tus documentos y las preguntas generales se contestan con una explicación completa. En Estándar, Gemini razona más antes de responder y tarda unos segundos más. Breve mantiene el ritmo anterior.
- **Código.** El asistente consulta funciones completas, lo que importan y sus pruebas, en más lenguajes. También puedes describir una función sin saber su nombre.
- **Idioma.** La respuesta sigue el idioma de la pregunta, aunque los documentos estén en otro.
- **Auto-Answer.** Las preguntas habladas sobre código usan las mismas fuentes que las escritas, y se muestran más respuestas a preguntas generales.

## [0.1.77](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.77) · 2026-12-19

[Informe técnico](docs/validacion-mac-0.1.77.md) · [Technical report](docs/validacion-mac-0.1.77.en.md) · [Comparar con la 0.1.76](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.76...v0.1.77)

- **Buscar en la reunión.** El asistente encuentra las intervenciones por palabras y por significado, también si preguntas en otro idioma. La comparación se hace en el Mac.
- **Auto-Answer.** Distingue mejor las preguntas habladas de las frases que solo empiezan como una pregunta.
- **Respuestas técnicas.** En Estándar, Gemini razona más antes de responder y dispone de más espacio. La respuesta tarda unos segundos más. Breve mantiene el ritmo anterior.
- **Fuentes del perfil.** Un PDF o una fuente nueva se añade solo a la sesión en la que lo incluyes, no a las demás reuniones del perfil.

## [0.1.76](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.76) · 2026-12-18

[Informe técnico](docs/validacion-mac-0.1.76.md) · [Technical report](docs/validacion-mac-0.1.76.en.md) · [Comparar con la 0.1.69](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.69...v0.1.76)

- **Reunión nueva.** Los PDF y las fuentes guardados en el perfil aparecen sin marcar y eliges cuáles usar. «Preparar otra sesión» conserva los que usó la sesión de origen.
- **Biblioteca.** Las reuniones de una y de varias sesiones comparten diseño. El grupo muestra la fecha de la última sesión.
- **Cabecera.** La biblioteca, la reunión y la captura comparten la barra. La línea separadora, la marca y Ajustes no se mueven al cambiar de pantalla.
- **Sin saltos.** El contenido ya no se desplaza al aparecer la barra de desplazamiento.
- **Listas de opciones.** Los selectores abren una lista con los colores y la letra de la app. Si el sistema no lo admite, se abre la lista de macOS.
- **Respuestas técnicas.** Mejoras en la selección de notas, las citas y las instrucciones para preguntas de código.
- **Gemini.** Las preguntas de código se reintentan una vez ante un 503, aunque el error llegue tarde.

## [0.1.69](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.69) · 2026-12-17

[Informe técnico](docs/validacion-mac-0.1.69.md) · [Technical report](docs/validacion-mac-0.1.69.en.md) · [Comparar con la 0.1.68](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.68...v0.1.69)

- **Código y requisitos.** Al preguntar qué hace una función y cómo cambiarla, puedes contrastar su comportamiento actual, la regla de tus notas y la propuesta de cambio. Las preguntas de arquitectura admiten respuestas en prosa.
- **Fuentes con citas.** Breve y Estándar comparten la selección de fuentes y las comprobaciones. La búsqueda distingue mejor los archivos de pruebas de las funciones cuyo nombre contiene la palabra `test`.
- **Ejemplos comprobables.** WhisperBuddy revisa cálculos compatibles con decimales, porcentajes y llamadas con varios argumentos. También comprueba que la respuesta cubra los casos pedidos, sin ejecutar tu proyecto.
- **Gemini.** La app respeta el tiempo de espera del proveedor y pausa los envíos al modelo tras dos avisos consecutivos de indisponibilidad, incluso si llegan al responder una sola pregunta.
- **Evaluación.** Las pruebas por parejas comparan el modelo, la pregunta y las líneas enviadas en el mismo orden. Distinguen la llegada del primer texto, el guardado y la relectura, y registran errores dentro de una respuesta HTTP 200.

## [0.1.68](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.68) · 2026-12-15

[Resultados y límites](docs/validacion-mac-0.1.68.md) · [English release report](docs/validacion-mac-0.1.68.en.md) · [Comparar con la 0.1.52](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.52...v0.1.68)

Esta versión de [WhisperDev](https://whisperdev.es/#whisperbuddy) reúne los cambios de las compilaciones locales 0.1.53 a 0.1.67 y las correcciones de la 0.1.68.

- **Fuentes.** La búsqueda bilingüe sigue funciones importadas y conserva tanto la implementación como los requisitos de las notas autorizadas. Distingue entre explicar código, proponer un cambio, decidir una arquitectura y medir un resultado.
- **Respuestas.** Los párrafos, listas, citas y bloques de código se conservan al leer la respuesta. Puedes copiar un bloque completo. La ventana integra los botones de cerrar, minimizar y ampliar. Reintentar y cambiar de proveedor tienen controles separados.
- **Fiabilidad.** Flash distingue los errores 503 iniciales de los recibidos durante la respuesta. Se limitan los reintentos y se conserva la espera del proveedor. Las mediciones separan la búsqueda local, la llegada del primer texto y el guardado final.
- **Ejemplos de ingeniería.** Se admiten grupos de ejemplos con entradas distintas y referencias a una regla que ya figura en la respuesta. El cálculo local detecta contradicciones verificables y recupera resultados actuales cuando una función llama a otra en expresiones compatibles.
- **Actualización.** Termina la captura antes de actualizar desde la biblioteca de la edición comunitaria 0.1.50 o 0.1.52. [Instalación manual y paquetes con firma propia](docs/whisperbuddy.md#actualizar-whisperbuddy).

En la comparación de 65 consultas, la búsqueda corregida cubrió las 65 frente a las 60 de la 0.1.52.

## [0.1.52](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.52) · 2026-12-14

[Pruebas, resultados y límites](docs/validacion-mac-0.1.52.md) · [English notes and results](docs/validacion-mac-0.1.52.en.md)

Esta versión pública de [WhisperDev](https://whisperdev.es/#whisperbuddy) incluye también los cambios de la 0.1.51, que solo se probó en local. [Comparar con la 0.1.50](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.50...v0.1.52).

- **PDF de entrevista.** La búsqueda local contrasta cada frase con el proyecto y el dato que pides. Comprueba unidades, decimales, periodos de pago y días de la semana. La cita conserva el archivo y la página física.
- **Interfaz.** El ejemplo de la biblioteca destaca el minuto de la intervención citada. Ajustes distingue el proveedor por defecto del que estás configurando. Los controles identifican el PDF que autorizas y los atajos tienen más contraste. Se redujo el destello al recibir una respuesta.
- **Actualización.** Desde la edición comunitaria 0.1.50, termina la captura y elige **Ver actualización → Instalar y reiniciar** en la biblioteca. Si un escaneo anterior solo mostraba el número de página, vuelve a adjuntar el original. [Otras versiones y copias con firma propia](docs/whisperbuddy.md#actualizar-whisperbuddy).

### Qué recuperó el buscador local

En las [180 preguntas de regresión](docs/validacion-mac-0.1.51.md), los aciertos pasaron de 119 a 149 en texto y de 84 a 148 en escaneos con pie digital entre la 0.1.50 y la 0.1.52. Estas preguntas se usaron durante el desarrollo.

En una [prueba aparte con 204 preguntas inéditas](docs/validacion-mac-0.1.52.md) se compararon la 0.1.51 y la 0.1.52 sobre los mismos documentos ficticios. Las cifras miden la recuperación de pasajes en el Mac, antes de generar la respuesta. No se usó Gemini.

| De la 0.1.51 a la 0.1.52 | Texto | Escaneo con pie digital | Escaneo sin pie |
| --- | ---: | ---: | ---: |
| Comparaciones con ambas citas, de 60 | 49 → 59 | 45 → 55 | 46 → 55 |
| Preguntas directas en español con cita, de 60 | 25 → 43 | 23 → 40 | 23 → 40 |
| Falsos positivos cuando faltaba el dato, de 60 | 10 → 14 | 11 → 15 | 11 → 15 |
| Aciertos en comparaciones y ausencias, de 120 | 99 → 105 | 94 → 100 | 95 → 100 |
| Aciertos totales, incluidos 24 controles en inglés, de 204 | 134 → 166 | 126 → 157 | 127 → 157 |

**Límite conocido.** En cada formato hubo cuatro preguntas más en las que el buscador devolvió pasajes aunque el dato faltaba. Conviene comprobar la página citada, sobre todo si un proyecto y una de sus tareas mencionan cantidades distintas.

## 0.1.51 · Validación local

[Pruebas, resultados y límites](docs/validacion-mac-0.1.51.md) · [English notes and results](docs/validacion-mac-0.1.51.en.md)

- **PDF de entrevista.** La búsqueda contrasta la pregunta y el dato en la misma frase traducida y reconoce cantidades en singular y plural. El OCR recupera escaneos breves junto a los márgenes. Vuelve a adjuntar el original si antes solo aparecía el número de página.
- **Preparación.** Puedes añadir PDF en ambos pasos, distinguir archivos homónimos y ver cuántos permiten compartir extractos con Gemini. Excluir un documento revoca ese permiso.
- **Ajustes.** Los controles caben en la ventana pequeña. Al volver de Actualizaciones se conserva la sección seleccionada y el foco del teclado.
- **Flotante.** Las pestañas siguen el orden de los paneles. Cada pista tiene su propio reintento y los avisos ocupan menos altura. Transcripción y respuesta conservan el mismo espacio.

## [0.1.50](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.50) · 2026-12-13

[Pruebas, resultados y límites](docs/validacion-mac-0.1.50.md) · [English notes and results](docs/validacion-mac-0.1.50.en.md)

Primera versión pública de [WhisperDev](https://whisperdev.es/#whisperbuddy) con actualizaciones desde la app. Incluye los cambios de la 0.1.49, que solo se distribuyó en pruebas locales. [Comparar con la 0.1.48](https://github.com/OrlandoHVProg/whisper-buddy/compare/v0.1.48...v0.1.50).

**Al actualizar desde la 0.1.48 o anterior**, guarda una copia de los datos, cierra la app e instala el DMG una vez. Actualiza los repositorios vinculados para renovar el índice.

- **Actualizaciones.** La biblioteca avisa al abrir si hay una versión nueva. Puedes desactivar el aviso en **Ajustes → Actualizaciones** e instalar la actualización verificada desde la biblioteca de la edición comunitaria.
- **Reuniones.** El flotante mantiene a la vista la respuesta y la transcripción. La biblioteca y Ajustes enlazan al estudio. Contrastar separa lo hablado, las notas y el código, y avisa si faltan citas.
- **Transcripción y audio.** Parakeet aprovecha las pausas de voz y Gemini Live acota el audio autorizado de las preguntas directas.

- En Entrevista se comparan CV, ofertas y preparación con citas por página. Un modelo multilingüe incluido en la app busca pasajes en español e inglés sin conexión. La búsqueda separa las fuentes del dato solicitado, contrasta varias páginas y comprueba la relación entre la empresa, la acción y la cifra antes de proponer una cita. Si una consulta documental carece de respaldo, la app puede avisar en local sin enviar la pregunta. El OCR recupera también escaneos con un pie digital breve. Para recuperar un cuerpo perdido, vuelve a añadir el original. [Pruebas locales](docs/pdf-retrieval.md).
- La búsqueda local reconoce operaciones en español e inglés y puede recuperar la función auxiliar que explica un cálculo.
- Cuando hay código y pistas relevantes, Gemini Flash recibe una guía basada en las referencias autorizadas. Para proponer una solución, se le pide explicar el resultado actual, concretar el cambio y comprobarlo con los datos de la pregunta.
- Las preguntas independientes se separan de los seguimientos. El idioma de la pregunta tiene prioridad sobre el de los archivos.
- Flash-Lite separa las citas de código de las de decisiones y borradores en preguntas técnicas independientes. Se aplica a consultas manuales estándar con Git y notas opcionales, sin contexto inicial ni otras fuentes. Los números llevan a las líneas originales. Los índices de una expresión como `items[1]` dentro de código se conservan.
- El repositorio incluye [casos sintéticos reproducibles](src-tauri/tests/fixtures/technical-qa/README.es.md) con código, acuerdos, propuestas y criterios de corrección.

## 0.1.49 · Validación local

[Resultados y límites](docs/validacion-mac-0.1.49.md) · [English notes and results](docs/validacion-mac-0.1.49.en.md)

- **Gemini y código.** Flash recibe por separado la evidencia y la pregunta completa. Si pides una solución, distingue el comportamiento observado de la propuesta y pide al modelo una prueba con su resultado esperado. En español, Auto conserva las condiciones que preceden a una pregunta de ingeniería en el mismo turno. Las respuestas técnicas del modelo recomendado ajustan el razonamiento a la longitud elegida.
- **Instalación comunitaria.** Al preparar el DMG se comprueban los permisos de lectura y ejecución para otras cuentas del Mac. Verificamos que coincidan con los del actualizador.
- **Preguntas sobre código.** La búsqueda sigue llamadas dentro del repositorio autorizado y distingue operaciones de lectura y escritura. Las citas nuevas pueden incluir el comentario de una función y completar una rama interrumpida por una declaración local. Las referencias anteriores conservan sus líneas.
- **Fuentes locales.** Las preguntas en español e inglés pueden encontrar palabras dentro de identificadores compuestos. El índice tiene en cuenta declaraciones cercanas y la función que contiene una variable. La búsqueda reconoce filtros SQL, condiciones y llamadas asíncronas contiguas. Las preguntas en español pueden encontrar tipos de datos y operaciones de colecciones escritos en inglés. Actualiza la fuente para incorporar esas pistas. Un archivo correcto puede contener varios fragmentos parecidos.
- **Contrastar.** La respuesta distingue lo dicho, lo documentado y lo implementado. El aviso «Fuentes sin citar» señala los grupos de evidencia enviados sin una cita que se pueda abrir.
- **Gemini Flash.** En consultas automáticas de datos concretos, el modelo predeterminado puede elegir turnos por número. La aplicación comprueba las citas y muestra el texto original. El idioma puede diferir del de la pregunta.
- **Gemini Live.** Para preguntas directas sobre datos, se acorta el audio de la pregunta y se conservan los antecedentes en el texto autorizado. El modelo predeterminado entrega la transcripción al terminar de generarla. Se recorta el silencio digital de los extremos del audio autorizado. El registro local distingue preparación, conexión, escritura y entrega sin guardar muestras.
- **Auto-Answer.** Reconoce preguntas que empiezan con una petición de pausa. Gemini Flash y Live aprovechan el silencio ya medido tras una pregunta directa y confirmada. Parakeet adelanta la transcripción y descarta el resultado provisional si se reanuda la voz durante la pausa.
- **Actualizaciones.** La biblioteca avisa al abrir si GitHub ofrece una versión estable más reciente. Desde Ajustes puedes comprobarla, desactivar el aviso o instalar y reiniciar. La app verifica el paquete y la versión firmada. Para pasar de la 0.1.48 a esta versión hay que usar el DMG una vez.
- **WhisperDev.** La biblioteca y Ajustes enlazan al [sitio del proyecto](https://whisperdev.es/). El enlace se oculta durante la captura.
- **Distribución.** La instalación desde el DMG ad hoc y la compilación local siguen disponibles sin suscripción de desarrollador de Apple. El proceso de publicación verifica la imagen y genera su suma SHA-256.

## 0.1.48

[English release notes](https://github.com/OrlandoHVProg/whisper-buddy/releases/tag/v0.1.48) · [Pruebas y límites](docs/validacion-mac-0.1.48.md)

**Antes de actualizar**, cierra la aplicación y guarda una [copia completa](docs/whisperbuddy.md#datos-y-copia-del-mac). Al abrir por primera vez se migra el historial al esquema 13 y el índice de fuentes al 3. Para volver a la versión anterior necesitas también sus bases de datos.

### Preparar y seguir la llamada

- La biblioteca permite buscar decisiones confirmadas, abrir la cita original y recuperar preguntas pendientes de una serie. La preparación rápida distingue el modelo de voz del proveedor de respuestas.
- Ajustes organiza las preferencias en cinco secciones con navegación por teclado. **Esta reunión** muestra los dispositivos aplicados, los cambios pendientes, los modelos y los permisos. Gemini Flash, Gemini Live y Ollama recuerdan sus modelos por separado.
- La prueba de diez segundos distingue silencio de falta de señal sin guardar ni enviar audio. El flotante reparte el espacio por igual entre transcripción y respuesta y permite plegar cada panel.
- Responder espera la intervención remota seleccionada. Cuando se pierde la interrogación de una frase que repite una acción prohibida, queda disponible para revisión manual.

### Fuentes y privacidad

- Aclarar y Contrastar buscan el tema de la intervención. Al incorporar una reunión anterior, el contexto reserva espacio para las notas y el código pertinentes. Contrastar distingue la petición, lo documentado y la implementación.
- Las búsquedas de código conservan los identificadores y dan prioridad a las llamadas verificables. El índice incorpora el final de las líneas largas de Markdown y código. Actualiza las fuentes para recuperar los pasajes omitidos en índices anteriores.
- Cada PDF y captura necesita autorización para Gemini. Las notas y los repositorios conservan su propio permiso de reunión o perfil. La app vuelve a comprobar los permisos antes de enviar, reintentar y guardar.
- Live descarta el audio pendiente al pausar, terminar o retirar el permiso. El registro local cuenta tramas y bytes de audio enviados en las consultas de Live completadas, sin guardar muestras en el registro.

### Revisar y entregar

- Separa las correcciones de texto o hablante de la confirmación de acuerdos. Revisa las clasificaciones antiguas antes de incluirlas en tickets.
- Elige la frase respaldada en un turno mixto. Una objeción no se puede aprobar cambiando solo el resumen. Corregir una cifra invalida la aprobación anterior.
- Reúne asuntos, resumen y documentos en **Revisar y entregar**. Solo las decisiones seleccionadas pasan al ticket y al brief. Los cambios de revisión y las citas desactualizadas quedan señalados.

## 0.1.47

Interfaz en español e inglés, con detección del idioma de macOS y un selector persistente en Ajustes. Cada reunión conserva su configuración de transcripción. La guía en inglés utiliza las etiquetas de la interfaz en ese idioma. [Validación](docs/validacion-mac-0.1.47.md).

## 0.1.46

Primera publicación con DMG para Apple Silicon, arranque desde una clonación limpia y configuración de proveedores con credenciales propias. Las fuentes aceptan archivos o carpetas Markdown y las citas abren su original. Puedes guardar resúmenes fechados en cualquier carpeta de notas, incluidos los vaults de Obsidian. El archivo autoalojado arranca como usuario sin privilegios al construirlo desde una copia con permisos restrictivos. [Validación](docs/validacion-mac-0.1.46.md).

## 0.1.45

Las intervenciones confirmadas muestran botones directos para sugerir una respuesta y editar la transcripción. En la barra flotante, Asistencia se abre con el icono de bombilla. [Validación](docs/validacion-mac-0.1.45.md).

## 0.1.44

El borrado de una sesión con miles de notas enlazadas limpia el índice en bloque y conserva las fuentes compartidas. El diálogo refleja el estado de la sesión si la limpieza queda pendiente. [Validación](docs/validacion-mac-0.1.44.md).

## 0.1.43

La vista previa de captura obtiene un fotograma de la ventana o pantalla elegida con el selector de macOS y detiene la captura. El permiso de la selección basta para generar la imagen. [Validación](docs/validacion-mac-0.1.43.md).

## 0.1.42

El resumen recupera acuerdos, requisitos y propuestas explícitos con sus citas cuando el borrador los omite. Los puntos recuperados quedan por revisar y se tienen en cuenta las sustituciones y las revisiones guardadas. [Validación](docs/validacion-mac-0.1.42.md).

## 0.1.41

Las consultas factuales de Ollama y las preguntas explícitas sobre acuerdos en Flash-Lite enlazan los extractos originales. Los seguimientos de inserciones concurrentes en PostgreSQL conservan la operación atómica cuando figura en las fuentes. El flotante restaura el tamaño y la posición al pasar entre pantallas de distinta escala. [Validación](docs/validacion-mac-0.1.41.md).

## 0.1.40

Guarda el proveedor y el motor de voz por reunión. Recupera la transcripción por pista sin cortar el WAV. Añade OCR con citas para las capturas, revisiones para entregables y borradores, y agrupación por ocurrencias de calendario. [Validación](docs/validacion-mac-0.1.40.md).

## 0.1.39

La biblioteca permite plegar las sesiones de cada reunión y recuerda el estado de cada grupo.

## 0.1.38

Retira la explicación repetida de Gemini Flash en las opciones de Asistencia.

## 0.1.37

Versión preparada para publicar el código de WhisperBuddy para Apple Silicon y el archivo autoalojado. La biblioteca agrupa sesiones de una misma preparación y muestra cuántas reuniones hay. Los entregables conservan su tamaño al cambiar de pestaña y Gemini admite un almacén local cifrado con contraseña. [Instalación](docs/DEVELOPMENT.md) · [Pruebas](docs/validation.md).
