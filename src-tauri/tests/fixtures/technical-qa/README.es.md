# Preguntas técnicas con fuentes locales

[English](README.md)

Cada batería reúne 30 preguntas sintéticas sobre tres proyectos independientes de TypeScript con notas Markdown. Estos casos publicados permiten detectar regresiones. Para medir el rendimiento ante preguntas inéditas, redacta otras de forma independiente.

## Preparación local

Desde la raíz del repositorio, usa Python 3.8+ con su biblioteca estándar y Git 2.32+. El verificador comprueba los hashes SHA-256, la rúbrica de cada batería, la distribución de casos, las rutas y los fragmentos de referencia. La preparación crea una carpeta nueva fuera de todo proyecto Git. Solo escribe el contenido de `files`, con un commit local por `repo` y sin remotos. Ambos pasos se ejecutan sin abrir la aplicación ni contactar con proveedores.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 "$QA/prepare.py" --check
OUT="$(mktemp -d)/sources"
python3 "$QA/prepare.py" --prepare "$OUT"
```

1. Usa un perfil de prueba aislado. Ejecuta `blind`, luego `reserve` y después las baterías adicionales. En cada batería sigue el orden `a`, `b`, `c`. Conecta **solo** la pareja del dominio indicado, empezando por `$OUT/blind/a/repo` y `$OUT/blind/a/notes`. Desconéctala antes de cambiar. Excluye del índice la carpeta de evaluación, los proyectos reales, las notas personales y las respuestas anteriores. Un proveedor en la nube puede recibir la pregunta y los fragmentos recuperados.
2. Respeta el orden de `cases`, con posiciones impares en español y pares en inglés. Envía únicamente `question` en una conversación limpia. Registra la primera respuesta completa, sus citas numeradas con ruta, líneas y texto, y el tiempo desde la consulta hasta el final de la respuesta, incluida la recuperación. Guarda aparte la versión, el modelo y los ajustes. Un error de servicio cuenta como fallo sin reintento.
3. Puntúa sin ver tiempos ni proveedor. Compara el significado con `expected` y coteja las líneas citadas con `files`. Exige el idioma solicitado, resultado, condiciones y unidades correctos y una solución viable o prueba cuando se pida. El comportamiento actual requiere citas de código y las decisiones requieren notas. Se acepta evidencia equivalente. Los fragmentos de `sources` orientan la revisión. Una lista de fuentes por sí sola resulta insuficiente.
4. Tras puntuar, cuenta como acierto combinado solo una respuesta correcta y respaldada por citas en **menos de 5000 ms**. Desglosa por idioma y tipo. Cada batería exige 24/30 en total y 15/18 en ingeniería, con seis casos de comportamiento y seis de contraste. Consulta la [rúbrica congelada](blind/rubrica.md).

Las baterías adicionales como `fresh` llevan los mismos cinco archivos, `a.json`, `b.json`, `c.json`, su propia `rubrica.md` y un manifiesto `SHA256SUMS` que cubra esos cuatro archivos. Congélalos antes de la primera ejecución.

## Verificar las puntuaciones publicadas

Ejecuta `python3 -B "$QA/score.py" --allow-incomplete` desde la raíz para cotejar el [CSV](../../../../docs/gemini-0.1.50.csv) con los casos congelados y los intervalos citados. Una respuesta truncada no supera la prueba conjunta. El programa conserva el dictamen registrado sobre el contenido y recalcula los aciertos combinados y de ingeniería exigiendo menos de 5000 ms en cada medición disponible de respuesta completa. Puedes indicar la ruta a otro CSV. Omite `--allow-incomplete` para rechazar series con filas pendientes al final. Una serie incompleta no puede superar el control.
