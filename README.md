# SleepyTimer

## Para qué sirve

SleepyTimer te permite elegir cuánto tiempo quieres que tu PC con Windows 11 siga encendida. Por ejemplo, puedes programar el apagado dentro de una hora antes de irte a dormir o dejar el equipo encendido un rato más mientras termina una descarga. El contador te muestra cuánto falta y puedes cancelar el apagado si cambias de idea.

La aplicación está escrita en Rust y usa el Programador de tareas de Windows. El temporizador sigue funcionando aunque cierres la ventana, siempre que tu sesión siga iniciada y el equipo esté activo.

## Descargar y usar

Descarga [SleepyTimer.exe para Windows 11 x64](https://github.com/Luizmod/SleepyTimer/releases/download/v1.0.0/SleepyTimer.exe) y ábrelo. No requiere instalación.

1. Ajusta las horas y los minutos con las flechas o escribe directamente sobre los números.
2. Pulsa **Programar apagado**. Puedes cerrar SleepyTimer y volver a abrirlo para ver el tiempo restante.
3. Pulsa **Cancelar apagado** para eliminar la tarea programada desde SleepyTimer.

Desde el icono de la paleta puedes elegir uno de los cuatro colores y alternar entre el diseño rectangular con barra de progreso y el redondo con anillo de progreso. La aplicación guarda las dos preferencias.

## Compilar

En Windows, usa Rust estable con la cadena de herramientas MSVC, las herramientas de compilación de C++ y el SDK de Windows. Desde la raíz del repositorio, ejecuta:

```powershell
cargo build --release --locked
```

El ejecutable queda en `target\release\SleepyTimer.exe`. Para ejecutar las pruebas, usa `cargo test --locked`.

## Créditos

El contador usa la fuente DSEG7 Classic de keshikan. [Licencia SIL Open Font License 1.1](assets/fonts/DSEG-LICENSE.txt).
