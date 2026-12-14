# Procedencia de la serie congelada

Preparada el 2026-12-14. Los bloques fueron designados como pendientes antes del envío. Sus archivos JSON conservan bytes, orden e identificadores del original. Se verificaron sus huellas contra los manifiestos congelados de origen. Las fuentes son copias independientes de las parejas del mismo origen y letra. Se comprobaron los textos y la ausencia de enlaces simbólicos y enlaces físicos compartidos. Solo las parejas de fuentes se indexan. No se infiere el historial de envíos a partir de los archivos.

| Destino | Origen | SHA-256 original y copia | Archivos de fuentes | Medición ausente |
| --- | --- | --- | ---: | --- |
| a.json | holdout/b.json | 62fc12663591bc8301f26c58a60f9d108f6dda9f73659b64a2088623e0faa9de | 21 | O09 |
| b.json | reserve/b.json | ef158ac5a622e17dc2a4dc2ba715b1f740c821d1c0e19706e4de7a6e00d1b4c8 | 21 | K06 |
| c.json | reserve/c.json | ee7c7ddb62ac78db55aaf842a2e3ff5d61c94e24e788bace8627065a9b8e2e23 | 20 | L03 |

## Registro previo

Se ejecuta la serie completa de 30 consultas en el orden de los archivos a, b y c y en el orden interno de cada archivo. Los tres bloques proceden de conjuntos reservados y se mantienen byte a byte. Se conservan sus identificadores. Se comprueba cada texto y cada ancla contra su propia pareja de fuentes. La ejecución prevista utiliza la versión 0.1.58 y gemini-3.1-flash-lite, con la revisión de código fijada antes de la primera consulta. Se crea una sesión de entrevista independiente por bloque, con longitud estándar, sin resumen previo, capturas, audio ni contexto heredado.

Se reserva un máximo de 40 intentos adicionales, incluidos los reintentos, y como máximo cinco por ventana móvil de 60 segundos. Dos consultas consecutivas afectadas por un 503 exigen archivar el prefijo observado y esperar un mínimo de 120 segundos o la espera mayor indicada por el proveedor antes de reanudar. Un 429 bloquea la serie. Solo se puede continuar con los casos aún no enviados. Una falta de presupuesto o un problema de integridad deja la serie incompleta. No se interrumpe por rendimientos intermedios ni se cambia el modelo o la configuración. Los jueces puntúan después de reunir los tres bloques y sin acceso a las mediciones. Se excluyen del material entregado a los jueces esta sección de registro y la constancia de origen.
