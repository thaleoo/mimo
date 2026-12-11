# Selector de juegos estilo konsola

## Intención

La sala de juegos hoy es una cuadrícula de tarjetas igual a la de
salvapantallas: plana, y no transmite nada de cada juego. Se quiere que
elegir un juego se sienta como estar frente a una consola retro o un
arcade: un estante de cartuchos, una pantalla con el juego en foco
corriendo, y la ficha del juego con más detalle.

## Metas

- Estante de cartuchos, uno por juego, más uno de «mimo elige».
- Pantalla con marco de consola que muestra el juego en foco **corriendo
  en modo demo**, con los juegos reales.
- Ficha del juego en foco: nombre, de qué trata (una o dos líneas),
  controles, récord y partidas jugadas.
- Histórico real: los récords se guardan en disco y sobreviven entre
  sesiones.
- MIMO sigue presente: se asoma sobre el estante y mira el cartucho
  elegido.
- Mismo manejo que hoy: ←→ elegir, enter jugar, m mimo elige, esc
  volver, clic en un cartucho.

## Fuera de alcance

- La sala de salvapantallas no cambia.
- Sin soporte de control (gamepad) ni de Stream Deck.
- Las reglas de los juegos no cambian.

## Lo que no puede pasar

- Que se parezca a una Game Boy, una Atari u otra consola reconocible:
  la carcasa y los cartuchos son de diseño propio.
- Que la demo haga ruido, o que mueva al MIMO real.
- Que el selector se rompa o se vea mal en terminales chicas.
- Que abrir la sala se sienta lento.

## Enfoques considerados

- **A. Consola con estante (elegido).** Pantalla con demo en vivo,
  ficha al lado, estante abajo. Muestra todos los juegos a la vez y el
  foco con detalle.
- **B. Máquina de arcade en carrusel.** Un mueble grande por juego, ←→
  los rota. Vistoso, pero solo se ve un juego a la vez; sin estante.
- **C. Cartuchos en cuadrícula con panel fijo.** Lo más barato, pero sin
  vista previa animada se queda corto.

Para la vista previa se eligió correr **los juegos reales en demo** (en
vez de animaciones dibujadas a mano): es lo más fiel y no pide siete
animaciones nuevas.

## Diseño

### Pantalla (terminal ancha)

```
 ┌─────────── pantalla ───────────┐   EYE PONG
 │                                │   tú contra mimo
 │     demo del juego, en vivo    │   ↑↓ mover · p pausa
 │                                │   récord: 7
 └────────────────────────────────┘
        ◕◕  (mimo asomado)
  ▄▄▄  ▄▄▄  ▄███▄  ▄▄▄  ▄▄▄  ▄▄▄  ▄▄▄  ▄▄▄
  █S█  █T█  █PON█  █R█  █B█  █A█  █P█  █?█
 ══════════════════════════════════════════
```

- **Pantalla:** marco de consola propio alrededor de un área de
  `PixelCanvas` donde se dibuja la demo. La demo recibe ese tamaño como
  su `World.size`, igual que cuando juega a pantalla completa.
- **Ficha:** a la derecha de la pantalla. Nombre en grande o resaltado;
  la descripción breve que ya existe (`blurb`) y una descripción nueva de
  una o dos líneas por juego, en inglés y español; los controles, tomados
  de `Activity::hints()`; el récord con su fecha y las partidas jugadas
  («récord 7 · 11 dic · 23 partidas»), si hay.
- **Estante:** fila de cartuchos sobre una repisa. Cada cartucho tiene un
  color propio y una etiqueta corta (letras o un ícono pequeño). El
  elegido sube una fila y su etiqueta se aviva. El de «mimo elige» lleva
  un «?».
- **MIMO:** ojos pequeños asomados sobre el estante, mirando el cartucho
  en foco; parpadea al cambiar y se emociona al insertar.

### Terminal angosta o baja

Si no cabe la pantalla con la ficha al lado, la ficha va debajo de la
pantalla. Si tampoco cabe la pantalla, se muestran solo el estante y la
ficha. Nunca debe entrar en pánico a ningún tamaño.

### Demo

- Al enfocar un cartucho, arranca una instancia nueva del juego en modo
  demo. Cambiar de cartucho la reemplaza.
- **Piloto automático:** cada juego expone `demo_key(&self) ->
  Option<KeyCode>`: la tecla que «apretaría» ahora, según su estado
  (lanzar en breakout y seguir la pelota; saltar en runner cuando se
  acerca un obstáculo; perseguir estrellas y esquivar rocas en catch;
  mover la paleta hacia la pelota en pong; golpear bichos y nunca a mimo
  en mole; repetir bien la secuencia en simon; elegir un vaso en shells).
  La demo llama a `on_key` con esa tecla. Basta con que se vea jugando:
  puede fallar.
- Cuando el juego termina (pierde o gana), la demo vuelve a empezar tras
  un momento.
- **Su propio MIMO:** la demo usa un `Mimo` y una `Personality` aparte,
  para que el MIMO real no se mueva por los eventos del juego.
- **En silencio:** mientras se actualiza la demo, los sonidos se
  silencian (por ejemplo, una bandera global en `sound` que `cue` respeta
  mientras dura la actualización).
- Solo se pinta el lienzo de la demo; el texto del juego (`draw_text`,
  puntajes) no se muestra dentro de la pantalla.

### Insertar y jugar

Enter (o clic en el cartucho elegido o en la pantalla): el cartucho baja
hacia la ranura en una animación corta y arranca el juego a pantalla
completa, como hoy. Al volver con esc, el foco queda en ese cartucho.

### «mimo elige»

Igual que hoy (`m` o el cartucho «?»): la mirada de MIMO salta entre
cartuchos y termina levantando uno, que luego se inserta.

### Histórico

- Un archivo de texto en la carpeta de datos (`paths::data()`, junto a
  `focus/`): `records`, una línea por juego:
  `pong 7 2026-12-11 23` (clave estable del juego, mejor puntaje, fecha en
  que se logró, partidas jugadas). Fácil de leer, editar o borrar, como
  los días de enfoque. Líneas raras se ignoran.
- Cada juego expone su puntaje de la partida (todos ya lo llevan). Al
  terminar una partida, o al salir del juego con una partida empezada, la
  app suma una partida y, si superó el récord, lo actualiza con la fecha
  de hoy, y guarda el archivo.
- Si se bate un récord, MIMO lo celebra (se emociona y lo dice en el
  aviso de la barra).
- Las partidas de la demo nunca cuentan.
- Las claves de juego son fijas en inglés (`simon`, `shells`, `mole`,
  `runner`, `breakout`, `catch`, `pong`), no dependen del idioma.
- En pong el puntaje es tu marcador en la partida contra MIMO.

## Piezas que se tocan

- `src/menu.rs`: estado del selector (foco, inserción, mimo elige) para
  la sala de juegos.
- `src/ui/menu.rs`: se queda para salvapantallas. Nuevo `src/ui/konsola.rs`
  (o similar) dibuja pantalla, ficha, estante y MIMO asomado, y resuelve
  los clics.
- `src/activities/games/*`: `demo_key` y `best` en cada juego.
- `src/activities/mod.rs`: `Activity::demo_key`, `Activity::best`,
  descripción larga por juego.
- `src/sound`: forma de silenciar las señales durante la demo.
- Nuevo `src/records.rs`: leer, actualizar y escribir el histórico.
- `src/app/`: registrar partidas y récords; el selector de juegos usa el
  nuevo dibujo.

## Pruebas

- El selector se dibuja sin pánico a cualquier tamaño, incluido muy
  chico.
- Cada juego en demo sale de su estado inicial y se ve jugando (por
  ejemplo, tras unos segundos de demo el estado ya no es Ready/Aim).
- La demo no emite sonidos ni cambia al MIMO real.
- Los clics en cartuchos eligen y el clic en el elegido inicia el juego.
- Las descripciones nuevas caben en la ficha en ambos idiomas.
- El histórico se lee y escribe sin perder datos, ignora líneas rotas, y
  la demo no lo toca.

## Lo que queda a criterio de quien construye

El arte exacto de la carcasa y los cartuchos, los colores de cada
cartucho, los tiempos de las animaciones y el tamaño de la pantalla
según la terminal, siempre que se respeten las restricciones de arriba.
