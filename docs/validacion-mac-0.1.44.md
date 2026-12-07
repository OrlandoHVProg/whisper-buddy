# WhisperBuddy 0.1.44 en macOS Apple Silicon

[English](validacion-mac-0.1.44.en.md)

## Borrado de una sesión con un índice grande

En 0.1.43, el borrado de una sesión ficticia se confirmó en el historial y quedó registrado como pendiente de limpieza. El diálogo seguía en «Borrando…» mientras SQLite retiraba de FTS5, uno por uno, los 87.501 fragmentos de 12.500 notas enlazadas. Una muestra del proceso confirmó que el trabajador seguía ejecutando el borrado seguro del índice.

A partir de 5.000 fragmentos afectados, 0.1.44 elimina los registros del índice y reconstruye FTS5 una sola vez en la misma transacción. Las fuentes que todavía tienen un permiso conservan sus extractos y citas. Las notas y repositorios originales quedan fuera del índice que se borra. La limpieza pendiente se retoma al iniciar la app. Si la limpieza falla después de confirmar el borrado en SQLite, el diálogo vuelve a consultar el historial y muestra el estado real de la sesión.

En un índice SQLite aislado con la misma configuración y 12.500 archivos de un fragmento, la retirada individual tardó 4,69 s y la reconstrucción en bloque tardó 35 ms. Las dos rutas conservaron las coincidencias compartidas y pasaron los controles de integridad. La medición del recorrido de la app se registra por separado.

Al abrir la 0.1.44 firmada, la limpieza que había quedado pendiente en la 0.1.43 terminó en unos 5 s. Se retiraron el permiso, los archivos del índice y el marcador de limpieza. La sesión siguió fuera del historial y FTS5 conservó su configuración de borrado seguro.

En un segundo recorrido nativo se borró otra sesión ficticia con 12.500 notas, 87.501 fragmentos y un único permiso de reunión. Los tiempos se midieron desde la confirmación, consultando SQLite cada 100 ms.

| Comprobación | Resultado |
|---|---|
| Historial | La fila de la sesión dejó de existir a los 124 ms. |
| Índice | El permiso y sus archivos se retiraron a los 2,83 s. |
| Limpieza completa | El marcador pendiente desapareció a los 3,14 s. |
| Biblioteca | El aviso de borrado y la búsqueda operativa ya eran visibles al observarlos a los 5,98 s. |
| Integridad | Los 54 permisos ajenos conservaron su huella. Los nombres y el contenido de las 12.500 notas originales coincidieron con la huella previa. Ambas bases devolvieron `ok` y FTS5 conservó el borrado seguro. |

## Compilación y pruebas

| Entorno | Resultado |
|---|---|
| Rust en Apple Silicon | 189 pruebas pasaron en 6,31 s. Las 17 de activación explícita quedaron fuera de la suite base. |
| TypeScript y Vitest | Compilación correcta. 100 pruebas pasaron y una quedó omitida. |
| Chromium con puente Tauri simulado | Pasaron 16 comprobaciones. Se distinguió el fallo que conserva la sesión de la limpieza pendiente que ya la retiró del historial. Ese caso tardó 207 ms. |
| Paquete instalado | DMG arm64 con el requisito de firma y el auxiliar de credenciales de la entrega anterior. Al abrir la app, el esquema de SQLite seguía en 12 y su comprobación de integridad devolvió `ok`. |

SHA-256 del DMG validado `55a07019b364a840f118a2ec7397cd0eb4952be6a2e36b43b4a54aaf941d99b7`.

## Repetición

En una sesión ficticia, enlaza una carpeta de notas como fuente de esa sesión. Espera a que se indexe. Desde la biblioteca abre **Borrar la sesión** y confirma. Comprueba que se cierra el diálogo, se retiran los fragmentos de la fuente exclusiva y se conservan las notas, las demás sesiones y las fuentes de perfil. Reabre la app y verifica que la sesión no aparece.

`cargo test --locked --lib deleting_a_meeting_with_a_large_index` comprueba una fuente exclusiva de más de 5.000 fragmentos y otra compartida. También valida las claves foráneas, las coincidencias de FTS5 y el formato de borrado seguro. La [batería de interfaz](validation.md#interfaz-con-datos-ficticios) cubre los dos resultados posibles ante un fallo durante el borrado.
