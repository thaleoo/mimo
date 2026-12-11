# MIMO: hacia dónde va

## 1. Qué es MIMO

Una criatura que vive en la terminal. No es una herramienta que tiene cara:
es una cara que, con el tiempo, puede acompañar lo que haces.

Principios que conviene no romper:

- **Primero criatura.** Toda función nueva debe sentirse como algo que MIMO
  hace, no como un panel más.
- **Tú mandas.** Cualquier tecla o movimiento interrumpe lo que MIMO hace solo.
- **Liviano.** Sin red, sin cuentas, sin base de datos. Lo que se guarde va
  en un archivo de texto local.
- **Nunca regaña.** Puede alegrarse o aburrirse; nunca hace sentir culpa.

## 2. Salones

La regla para clasificar:

| salón             | pide tu input | MIMO lo empieza solo | se interrumpe con cualquier tecla |
| ----------------- | ------------- | -------------------- | --------------------------------- |
| **Casa**          | opcional      | —                    | —                                 |
| **Salvapantallas**| no            | sí, cuando se aburre | sí, si lo empezó él               |
| **Juegos**        | sí            | no (a lo sumo invita)| no, las teclas son el juego       |

### Salvapantallas

| actividad       | estado | notas |
| --------------- | ------ | ----- |
| Luciérnagas     | hecho  | MIMO sigue una con la mirada |
| Acuario         | hecho  | peces, burbujas, plantas; espacio o clic da comida |
| DVD             | hecho  | los ojos rebotan; esquina = cambio de color y emoción |
| Noche estrellada| hecho  | en una colina: vía láctea, luna, cabaña, satélites; pide deseos a estrellas fugaces |
| Lluvia          | hecho  | gotas y salpicaduras; un trueno lo despierta asustado |
| Nieve           | hecho  | se le acumula encima de los ojos y se la sacude |
| Viaje           | hecho  | gigante con anillos, mundo con ciudades, galaxia, nebulosa, agujero negro, estrella |

### Juegos

| juego                 | estado | notas |
| --------------------- | ------ | ----- |
| Sigue los ojos (Simón)| hecho  | secuencia de miradas, cada ronda una más |
| Concurso de miradas   | hecho  | párpados que tiemblan; el primero que parpadea pierde |
| Eye Pong              | hecho  | tus ojos son las paletas; el mouse mueve la tuya |
| Trile                 | hecho  | tres vasos; su pista miente a veces, y su cara lo delata |
| ~~Reflejos~~          | retirado | se cambió por breakout y atrapar (7 juegos por salón) |
| Corredor              | hecho  | salta cables, se agacha bajo bichitos; acelera hasta un tope |
| Breakout              | hecho  | la cara es la paleta; el ojo que recibe la pelota hace un guiño |
| Atrapar               | hecho  | estrellas +1, corazones +5, piedras quitan vida; su cara reacciona |

Un juego no se empieza solo, pero MIMO podría **invitarte**: si lleva rato
aburrido y tú estás presente (moviste el mouse), mira hacia el salón de juegos
y dice «¿jugamos?». Aceptar es un toque; ignorarlo no tiene costo.

## 3. Más vida

Hecho:

- Sigue el puntero, se queja si le pinchas un ojo («hey!», y «stop it» si
  insistes), cosquillas al frotarle los ojos, se marea si lo arrastras.
- Se revuelve si pasas el mouse mientras duerme; un clic lo despierta.
- Nota cuando vuelves a su ventana («hi!») tras un rato fuera.
- Hora en el encabezado; de noche (23:00–06:00) le da sueño antes.

Pendiente:

- **Sueños:** mientras duerme, una burbujita con lo que sueña (lo último
  que jugaron).
- **Rutina del día:** bostezo de mañana, más inquieto a media tarde.
- **Memoria corta:** recuerda tu récord de la sesión y se alegra si lo superas.
- **Reacción a la máquina:** nervioso si el CPU está alto (agrega una
  dependencia; después).

## 4. Hacia dónde llevarlo

### ¿Agente con chat?

No lo recomiendo como siguiente paso:

- Ya tienes agentes en la terminal (Claude Code y otros). MIMO competiría en
  lo que otros hacen mejor y perdería lo que lo hace único.
- Un chat convierte a MIMO en una caja de texto con ojos. Su gracia es que
  **no habla**: se expresa con la mirada.
- Trae red, llaves, costos y latencia a algo que hoy arranca en milisegundos.

Lo que sí vale la pena es una **barra de comandos** (`:` como en vim):
`:meta 4h`, `:pausa`, `:sigue`, `:juegos`. No es un chat, es un atajo. Si algún
día quieres conectarle un modelo, esa barra es la puerta, sin rehacer nada.

### ¿Solo compañía o algo útil?

Las dos cosas, en este orden: **compañía primero, y una sola utilidad que
encaje con su naturaleza.** Tu sistema anti-pomodoro encaja muy bien,
porque MIMO ya sabe estar atento, aburrirse y dormirse.

### Ritmo: el anti-pomodoro con MIMO

La idea: en vez de que una herramienta te diga cuánto trabajar y cuánto
descansar, **tú decides** cuánto tiempo efectivo quieres hoy, y cuándo
pausar y retomar. MIMO acompaña y lleva la cuenta.

**Multiuso, no solo estudio.** El concepto central no es «estudiar» sino
«tiempo efectivo elegido por ti». Cada bloque puede llevar una etiqueta
opcional (estudio, código, lectura, escritura…), y el resumen del día las
separa. Es la misma mecánica para todo.

Cómo se sentiría:

1. **Meta del día:** `:meta 4h`. Sin meta también funciona: solo suma.
2. **Empezar:** `:sigue estudio` (o una tecla). MIMO se pone atento y en el
   encabezado aparece el tiempo efectivo de hoy: `2h 10m / 4h`.
3. **Pausar cuando tú quieras:** `:pausa`. MIMO se relaja; si la pausa es
   larga, se va a sus salvapantallas, sin reclamar nada.
4. **Retomar:** `:sigue`. MIMO te recibe contento.
5. **Llegar a la meta:** una pequeña celebración (emocionado, un «¡listo!»).
   Si sigues, sigue sumando, sin presión.
6. **Resumen:** `:hoy` muestra el día; `:semana`, una barrita por día.

Qué **no** hace: no te interrumpe para mandarte a descansar, no cuenta
pausas como fracaso, no manda notificaciones.

Detalles a decidir:

- **¿Qué cuenta como efectivo?** Propuesta: lo que tú marcas como activo,
  sin detección automática. MIMO no ve tus otras ventanas, y adivinar sería
  impreciso e invasivo.
- **Pausa olvidada:** si llevas 2 h «activo» sin tocar nada, MIMO lo nota y
  pregunta al volver («¿seguías?»), y tú decides si se cuenta.
- **Guardado:** un archivo de texto por día en `~/.local/share/mimo/`
  (una línea por bloque: inicio, fin, etiqueta). Legible y fácil de borrar.
- **Dónde vive en la interfaz:** no como un salón, sino como un modo que
  acompaña cualquier salón: el contador en el encabezado y MIMO atento.

## 5. Orden sugerido

1. ~~Salones, hora, mouse y foco~~ (hecho)
2. ~~Simón, concurso de miradas, acuario~~ (hecho)
3. ~~Trile, reflejos, noche, lluvia, nieve, corredor~~ (hecho)
4. ~~Sonido sintetizado y pestaña de ajustes~~ (hecho)
5. ~~Música lo-fi generada~~ (hecho)
6. ~~Barra de comandos `:`~~ (hecho)
7. ~~Ritmo (meta, sigue y pausa, resumen del día, guardado local)~~ (hecho: modo enfoque)
8. Sueños e invitaciones a jugar
