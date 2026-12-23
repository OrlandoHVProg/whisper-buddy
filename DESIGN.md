---
name: WhisperBuddy
description: Asistente de reuniones para macOS.
---

# Diseño de WhisperBuddy

[English](DESIGN.en.md)

La biblioteca organiza sesiones, la preparación las configura en dos pasos y la llamada combina transcripción y asistencia. La ventana flotante mantiene a mano los controles y permite plegar sus paneles. [Interfaz](docs/interface.md).

## Cabecera

La biblioteca, la reunión y la captura comparten una barra de 68 px con los controles de ventana y la marca a la izquierda y Ajustes al final. La línea separadora queda siempre a la misma altura. El título y el estado de la reunión van en una franja debajo. Los avisos de progreso flotan sobre el contenido. Al estrechar la ventana, los botones de una reunión pasan a iconos.

## Ajustes y controles en directo

Ajustes reúne audio, transcripción, asistencia, ventana e idioma y publicación en una barra lateral. Usa las flechas para cambiar de sección, Inicio o Fin para saltar a un extremo, Tab para entrar en los controles y Escape para volver. Desde la biblioteca, la barra lateral muestra el proveedor predeterminado para nuevas reuniones.

Con una sesión abierta, **Esta reunión** muestra el proveedor, los modelos y los permisos de Gemini. Las cifras indican cuántos elementos autorizaste, aunque todavía no se haya enviado ninguna consulta. Antes de finalizar la sesión también ves los dispositivos de audio. Si hay un cambio pendiente o una pista necesita reconexión, Ajustes abre **Audio**. Puedes volver a **Esta reunión** para ver la selección que sigue aplicada. **Asistencia** distingue el modelo de la sesión, las ediciones pendientes y el valor para reuniones nuevas.

En el flotante, la transcripción y la respuesta empiezan a partes iguales. El texto de ambas columnas usa el mismo tamaño, peso e interlineado. La barra mantiene a mano Responder, capturar, pausar y terminar. Con Asistencia abierta, el selector indica el proveedor y la barra muestra el canal o un permiso pendiente. Al cerrar Asistencia, el nombre del proveedor vuelve a la barra.

## Lectura de respuestas

El asistente, el flotante y las sugerencias guardadas comparten el mismo visor. Cada ejemplo conserva su línea y las citas agrupadas quedan junto a la afirmación. En las propuestas técnicas con un primer grupo de hechos citados, «Según las fuentes» y «Propuesta» separan la evidencia de la recomendación. Las comprobaciones con varios pares de entrada y salida se leen en filas independientes.

Las expresiones cortas usan la tipografía monoespaciada del sistema. Los bloques de código conservan la sangría y ofrecen «Copiar código». Un panel de hasta 380 px de ancho ajusta visualmente las líneas largas sin cambiar el texto copiado. Los fragmentos de TypeScript, JavaScript, Python y Rust con el lenguaje indicado distinguen palabras clave, cadenas y comentarios.

## Apariencia

El tema oscuro usa carbón para las superficies y lavanda para las selecciones, el foco y las acciones principales. El ámbar señala incidencias y el coral identifica la grabación y las acciones destructivas. Un violeta apagado con el icono del ojo tachado marca lo que no se va a contar en una entrevista. Ocultar una frase o terminar la lectura no mueve el texto. El fondo de la ventana flotante sigue el control de opacidad entre 32 % y 100 %. Respeta la preferencia del sistema para reducir la transparencia.

Instrument Sans se incluye bajo SIL OFL. Las marcas de tiempo usan una fuente monoespaciada. Mantén visibles el foco de teclado, el estado de cada pista y las citas. [Estilos](src/whisperbuddy/workspace.css) · [Licencia de la fuente](docs/licenses/instrument-sans-OFL.txt).

Los selectores abren una lista con los colores de la app y conservan el teclado del sistema. Los paneles que se desplazan reservan el ancho de la barra para que el contenido no se mueva cuando aparece.

Una reunión se lee igual con una sesión o con varias: título y datos en el mismo margen y los controles en la última columna. El grupo indica cuántas sesiones tiene y la fecha de la última.

En la biblioteca, la fila de ejemplo seleccionada y su cita muestran el mismo minuto. En una llamada, las marcas de tiempo usan cifras de ancho fijo y los atajos se distinguen del nombre del botón. En el flotante, los dos paneles comparten texto de 15 px, peso 450 e interlineado 1,42. La marca de tiempo ámbar y la etiqueta de estado distinguen el texto provisional.

El ajuste **Proveedor por defecto** elige el asistente de las próximas reuniones. **Configurar proveedor** permite editar otro proveedor sin cambiar esa elección. En la preparación, cada permiso indica el nombre del archivo y su posición si hay duplicados.

## Movimiento

El chevrón de la biblioteca gira al plegar una reunión. El contenido de un paso de preparación o diálogo puede desplazarse hasta 4 px al abrirlo con el puntero. Una respuesta recién terminada recibe un realce de 120 ms si su tarjeta está visible. El foco, las acciones de audio y los controles nativos responden de inmediato. Se usa CSS para estas transiciones y se suprime el movimiento con la preferencia del sistema. [Interfaz](docs/interface.md).
