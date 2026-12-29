<!-- README.md 3944a31a50fd -->

<img src="assets/logo.svg" width="96" alt="">

# Organics EXR Compressor

[English](README.md) | [Deutsch](README.de.md) | Español

Reescribe secuencias OpenEXR con compresión sin pérdida y comprueba cada archivo bit a bit antes de reemplazar nada.

![La ventana con una lista de secuencias, las opciones y el registro](docs/screenshot.png)

Está pensado para renders que se escribieron sin compresión. Hay una ventana y una línea de comandos, y ambas hacen el mismo trabajo. En la ventana solo faltan `--force` y `--sequential`.

| Lo que hace | Lo que no hace |
|---|---|
| Comprimir con `rle`, `zips`, `zip` o `piz`, o quitar la compresión con `none` | Escribir métodos con pérdida como `dwaa` o `b44` |
| Conservar todas las partes, capas, nombres de canales, manifiestos de Cryptomatte y demás atributos | Cambiar la profundidad de bits, la resolución o el color |
| Conservar la profundidad de bits de cada canal: half, float o uint | Comprimir EXR deep o canales con submuestreo |
| Escribir en una carpeta nueva o reemplazar los originales | Hacer una copia de seguridad |
| Copiar sin cambios todo lo demás que haya en la carpeta | Seguir enlaces simbólicos |

Sin telemetría y sin accesos propios a la red. Tus archivos pueden estar en una unidad de red.

## Lee esto primero

- **Guarda una copia de seguridad, sobre todo antes de reemplazar originales.** Esta es la versión 0.1.0. La comprobación detecta muchos errores, pero también es software.
- **Una carpeta de salida es la opción más segura.** Así el origen solo se lee. Compara algunos fotogramas en tu programa de composición antes de borrar nada.
- **Reemplazar no se puede deshacer.** Cada original se reemplaza justo después de su propia comprobación. Si cancelas a la mitad, una parte de la secuencia queda comprimida y el resto no. Para los programas que leen EXR no es un problema, pero conviene saberlo.
- **No lo uses con fotogramas que todavía se están renderizando.** Un archivo que cambia durante el trabajo se deja como está y se notifica. Queda un intervalo mínimo entre el último vistazo y el reemplazo.
- **Reemplazar necesita espacio libre** para tantos archivos como se procesen a la vez, porque cada archivo nuevo se escribe primero junto al original.

## Instalar

Hay dos formas: una descarga lista para macOS y Windows, o tu propia compilación a partir del código fuente. Las dos dan el mismo programa.

### Descargar

1. Abre la [última versión](https://github.com/organicspline/organics-exr-compressor/releases/latest) y descarga el archivo para tu sistema: `macos.zip` para macOS 11 o posterior, en Apple silicon e Intel, o `windows-x64.zip` para Windows de 64 bits.
2. Descomprímelo por completo. La carpeta contiene el programa y los textos de las licencias. En un Mac, mueve la app a "Aplicaciones".
3. Inícialo. La primera vez aparece un aviso, porque el programa no está firmado con un certificado de pago de Apple o Microsoft.

**macOS:** Cierra el aviso. Abre Ajustes del Sistema, "Privacidad y seguridad", baja hasta "Seguridad" y elige "Abrir igualmente". El botón aparece durante una hora aproximadamente después del primer intento. [Descripción de Apple](https://support.apple.com/es-es/guide/mac-help/mh40616/mac)

**Windows:** En la ventana "Windows protegió su PC", elige "Más información" y después "Ejecutar de todas formas". Un equipo de empresa o Smart App Control en Windows 11 puede bloquear por completo los programas sin firmar. No desactives esa protección por esta herramienta.

**Comprueba el archivo.** El aviso tiene razón: ni Apple ni Microsoft han revisado este programa. Lo que puedes comprobar es si GitHub compiló el archivo a partir del código público. Para eso necesitas la [GitHub CLI](https://cli.github.com), con la sesión iniciada en cualquier cuenta:

```text
gh attestation verify organics-exr-compressor-0.1.0-macos.zip --repo organicspline/organics-exr-compressor
```

Tiene que terminar sin errores. Descarga el programa solo desde esta página. Si prefieres no confiar en un archivo ya compilado, compílalo tú.

### Compilarlo tú

Esto también funciona en Linux. Necesitas [Rust](https://rustup.rs) 1.95 o posterior:

```text
git clone https://github.com/organicspline/organics-exr-compressor
cd organics-exr-compressor
cargo build --release
```

La compilación ocupa unos 700 MB en la carpeta `target`. Después puedes borrarla si guardas el programa en otro sitio.

El programa es entonces `target/release/organics-exr-compressor`, en Windows con `.exe`. Es un solo archivo que puedes poner donde quieras. En Windows, Rust necesita además las herramientas de compilación de C++ de Visual Studio, `rustup` te informa sobre ellas. En Linux, el diálogo de carpetas necesita un escritorio con portales XDG.

Con un agente de programación como Claude Code también puedes abrir el repositorio y pedirle que siga [`skills/setup/SKILL.md`](skills/setup/SKILL.md). Compila el programa contigo y lo prueba con copias de algunos fotogramas.

Para quitarlo, borra la app o el archivo. No guarda ninguna configuración.

## Usar

### Ventana

Inicia el programa sin argumentos. La ventana empieza en inglés. El menú de la derecha la cambia a alemán o español hasta que la cierres. El registro de un proceso terminado conserva su idioma. Los textos de error de tu sistema y de la biblioteca EXR se quedan como están, y la línea de comandos siempre está en inglés.

1. Elige la carpeta de origen. Sus secuencias aparecen en la lista, con los fotogramas que faltan y los archivos de tamaño inusual. El tamaño de imagen, los canales y la compresión se leen solo del primer fotograma.
2. Elige una carpeta de salida o marca "Reemplazar los originales (sin carpeta de salida)".
3. Pulsa "Comprimir" y confirma.

Si cierras la ventana durante el proceso, primero pregunta y luego termina los archivos en curso.

### Línea de comandos

Los ejemplos llaman al programa por su nombre. Eso funciona si su carpeta está en tu `PATH`. Si no, escribe la ruta completa, por ejemplo `target/release/organics-exr-compressor`. En la descarga para Mac, el programa está dentro de la app: `"/Applications/Organics EXR Compressor.app/Contents/MacOS/organics-exr-compressor"`.

```text
organics-exr-compressor renders --inspect
organics-exr-compressor renders -o renders_zip
organics-exr-compressor renders/beauty.0001.exr -o test
organics-exr-compressor renders --in-place
```

| Opción | Significado |
|---|---|
| `-o`, `--out FOLDER` | escribir en esta carpeta, con las mismas subcarpetas |
| `--in-place` | reemplazar los originales. Empieza de inmediato, sin preguntar |
| `-z`, `--compression METHOD` | `none`, `rle`, `zips`, `zip` (predeterminado) o `piz` |
| `-j`, `--jobs N` | archivos a la vez. De forma predeterminada se elige según el número de núcleos y el tamaño de los archivos |
| `--sequential` | un archivo cada vez, con todos los núcleos trabajando en él |
| `--force` | reescribir también los archivos que ya usan el método elegido |
| `--inspect` | mostrar qué hay en el origen y parar. Los detalles salen del primer fotograma de cada secuencia |
| `--no-verify` | omitir la comprobación. No es posible con `--in-place` |
| `--no-recurse` | ignorar las subcarpetas |
| `--no-extras` | no copiar los archivos que no son EXR |

Códigos de salida: `0` terminado, `1` falló al menos un archivo o una carpeta, o se omitieron enlaces simbólicos y archivos especiales, `2` rechazado antes de escribir nada.

En Windows el programa es una aplicación de ventana. La shell no espera a que termine y muestra el prompt demasiado pronto. Usa `start /wait` en cmd o `Start-Process -Wait` en PowerShell si necesitas el código de salida.

### Velocidad y unidades de red

Lo que tarda el proceso depende de tres ajustes.

**Método.** Ninguno tiene pérdida. Se diferencian en tamaño y tiempo.

| Método | Cómo funciona | Cuándo usarlo |
|---|---|---|
| `zip` | zip, en bloques de 16 líneas | el predeterminado y lo habitual para renders |
| `zips` | zip, línea por línea | si tu programa lee líneas sueltas. Los archivos suelen ser algo más grandes que con `zip` |
| `piz` | wavelet | suele ir bien con imágenes con grano |
| `rle` | codificación RLE | muy rápido, pero ahorra poco |
| `none` | sin compresión | si un programa no puede leer archivos comprimidos |

**Archivos a la vez.** "automático" usa el número de núcleos menos dos, como máximo 16. Con archivos de más de 300 MB usa como máximo 4, y de más de 800 MB como máximo 2, porque cada uno ocupa el doble de su tamaño en la memoria. Para elegir tú el número, desmarca "automático" y escríbelo, o usa `-j` en la línea de comandos.

**Un archivo con todos los núcleos.** `--sequential` procesa los archivos de uno en uno, con todos los núcleos trabajando en cada uno. Es lo que menos memoria necesita y va bien con archivos sueltos muy grandes. Solo existe en la línea de comandos.

**En una unidad de red** suele ser la conexión la que marca el ritmo, no el procesador. El original completo viaja hasta tu equipo, el archivo nuevo, más pequeño, viaja de vuelta, y para la comprobación se lee otra vez. "automático" no sabe lo rápida que es tu conexión. Si el proceso va lento o molesta a otras personas en la red, prueba con menos archivos a la vez, por ejemplo 2 o 4. Si el procesador tiene poco que hacer y la conexión es rápida, prueba con más. En Windows, la ventana muestra "unidad de red" junto al número cuando la carpeta de origen está en una. En macOS y Linux no aparece, pero el consejo es el mismo.

Sin la comprobación te ahorras la segunda lectura. Solo es posible con una carpeta de salida, y no es buen sitio para ahorrar tiempo si después quieres borrar los originales.

### Ejemplo

Esto crea dos fotogramas de prueba y los comprime. Para ello necesitas el código fuente y unos 300 MB de espacio:

```text
cargo run --release --example make_test_frames -- frames 2
cargo run --release --bin organics-exr-compressor -- frames -o frames_zip
```

El final de la salida, los tiempos dependen de tu equipo:

```text
done: 2 compressed, 0 unchanged, 0 failed
time: 0.8 s   throughput: 310.7 MB/s   (2 files)
before: 245.2 MB   after: 42.4 MB   saved: 202.8 MB (82.7%)
```

Los fotogramas de prueba son fáciles de comprimir. [Qué dice esto sobre los renders reales](#mediciones)

### Qué acaba en la carpeta de salida

La carpeta de salida debería poder sustituir al origen. Los archivos que ya usan el método elegido, los EXR deep, los EXR dañados y todos los demás formatos se copian sin cambios. Los archivos con el mismo nombre en la carpeta de salida se sobrescriben, y el resumen dice cuántos. Lo que no se pudo leer y los enlaces simbólicos que se omitieron aparecen en una lista, y el resumen indica que la salida está incompleta.

El programa se niega a empezar si la carpeta de salida es el origen, está dentro de él o lo contiene. Con `--no-recurse` y con un solo archivo, solo se rechaza la propia carpeta de origen. Eso también funciona con enlaces simbólicos, otras grafías y rutas relativas.

## Cómo funciona la comprobación

1. El archivo nuevo recibe un nombre temporal único junto a su destino y se guarda en el disco con `fsync`.
2. Se vuelve a leer y se compara con el original: partes, tamaños, nombres de canales, profundidades de bits, atributos y todos los píxeles. Los píxeles se comparan como bits, no como números. Eso importa con NaN, que nunca es igual a sí mismo, y con -0,0, que es igual a 0,0.
3. Los atributos de la cabecera se comparan una segunda vez como bytes sin procesar, sin la biblioteca EXR.
4. El programa mira si el origen ha cambiado mientras tanto.
5. Solo entonces el archivo nuevo recibe su nombre definitivo.

Si falla un paso, el archivo nuevo se borra, el original se queda y el archivo se notifica como error. Los archivos que solo se copian se comparan byte a byte.

**Lo que la comprobación no puede ver:** la escritura y la lectura usan la misma biblioteca, [exr](https://github.com/johannesvollmer/exrs). Un error que cometa con los píxeles de la misma manera en ambas direcciones pasaría inadvertido. [`tests/crosscheck.py`](tests/crosscheck.py) compara dos carpetas con la biblioteca oficial de OpenEXR en su lugar. Además, el archivo nuevo se suele leer de la memoria del sistema y no del disco mismo.

## Límites

- **Los EXR deep y los canales con submuestreo** no los puede leer la biblioteca. Esos archivos se copian o se dejan como están.
- **Los archivos multiparte cuyas partes no coinciden** en display window, relación de aspecto de píxel, código de tiempo o cromaticidades no se reescriben. La biblioteca guarda estos valores solo una vez por archivo y perdería los demás.
- **Los orígenes con pérdida** como `dwaa` se pueden reescribir sin pérdida. Los archivos suelen crecer, y los píxeles son los que decodifica esta biblioteca. Otro decodificador puede dar valores ligeramente distintos.
- **Al reemplazar**, los permisos y la fecha de modificación se conservan donde el sistema lo permite. Las listas de control de acceso, los atributos extendidos como las etiquetas del Finder y, en Windows, el propietario no se conservan.
- **Enlaces duros:** los otros nombres de un archivo reemplazado siguen apuntando a la versión antigua, sin comprimir. En ese caso no se ahorra espacio.
- **Los enlaces simbólicos** dentro del origen ni se siguen ni se copian. La propia carpeta de origen puede ser un enlace simbólico.
- **Tras Ctrl+C, un cierre inesperado o un corte de luz** pueden quedar archivos que terminan en `.exr-compressor.tmp`, junto a los originales o en la carpeta de salida. Repite el mismo comando para terminar el trabajo. En el origen se reconocen y no se copian. Puedes borrarlos cuando no haya ningún proceso en marcha.
- **Unidades de red:** las pruebas automáticas también se ejecutan en un recurso compartido SMB, en Windows y en Linux. Allí ambos extremos son el mismo equipo, así que no dicen nada sobre la velocidad ni sobre una conexión que se corta. Otros sistemas como NFS, y un Mac con una unidad de red, no están probados.
- **Sin probar:** archivos deep reales. Las pruebas automáticas se ejecutan en Windows, Linux y macOS, en Windows sin los casos de enlaces simbólicos y archivos ilegibles. La ventana se probó en macOS y Windows, no en Linux.
- **Traducciones:** un modelo de IA escribió los README en alemán y en español y los textos de la ventana en estos idiomas. Ningún hablante nativo los ha revisado todavía. Si hay diferencias, prevalece el texto en inglés.

## Mediciones

12 fotogramas sintéticos, 1920x1080, 22 canales (13 half, 9 float), 1,4 GB en total, en un portátil con chip de Apple. Mediana de tres ejecuciones, 8 archivos a la vez. El portátil también estaba haciendo otro trabajo, y los archivos de origen ya estaban en la memoria.

| Método | Tamaño después | Tiempo con comprobación | Tiempo sin ella |
|---|---|---|---|
| `rle` | 1,1 GB, 77 % | 0,9 s | 0,7 s |
| `zips` | 261 MB, 18 % | 1,7 s | 1,5 s |
| `zip` | 255 MB, 17 % | 2,2 s | 1,7 s |
| `piz` | 794 MB, 54 % | 4,3 s | 2,4 s |

**Estas cifras no predicen nada sobre renders reales.** Los fotogramas son degradados suaves con un poco de ruido. Cuánto ahorras depende de tus imágenes, y en una unidad de red es la conexión la que decide el tiempo. Prueba con algunos fotogramas tuyos.

Para repetirlo: `cargo run --release --example make_test_frames -- frames`

## Herramientas relacionadas

- [`oiiotool`](https://openimageio.readthedocs.io) de OpenImageIO convierte entre muchos formatos y puede fijar la compresión con `--compression`. También se ocupa del color, del cambio de tamaño y de mucho más.
- [`exrmetrics`](https://openexr.com) de OpenEXR mide métodos de compresión, y con `--convert -z zip` reescribe un archivo.
- [`exrheader` y `exrcheck`](https://openexr.com) de OpenEXR muestran los atributos de un archivo y comprueban si es válido.

Estas trabajan con los archivos que indicas. Esta herramienta añade el manejo de carpetas enteras, la comparación y el reemplazo seguro.

## Contribuir

Lo más útil son los archivos que se rechazan o se notifican como erróneos aunque estén bien. Adjunta solo archivos que puedas compartir. Es un proyecto personal gratuito, sin promesa de soporte. Para problemas de seguridad, consulta [SECURITY.md](SECURITY.md).

## Licencia

[Apache-2.0](LICENSE). Las licencias de los paquetes y las fuentes que contiene el programa están en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Sin afiliación con el proyecto OpenEXR ni con la Academy Software Foundation.
