# ACCU
Es la caja amarilla gigante que está en el centro del Ter. Está hecha de kevlar y tiene que cumplir bastantes normas a nivel mecánico, que no son nuestro problema.

Tiene 2 zonas principales:
- **Los packs**, que ocupan la mayoría del espacio. Son las propias celdas de la batería, con la electrónica mínima necesaria para medir el estado de cada una.
- **La zona de la electrónica**, donde está todo lo demás.

En nuestro caso (en 2027; si por algún motivo alguien lee esto dentro de más de un año, me sorprendería) todas las celdas están en serie y la tensión máxima del accu es de unos 550 V. Las celdas tienen que estar separadas en segmentos, limitados por normativa en tensión máxima, energía máxima y masa (EV 5.3.4). Entre los segmentos tiene que haber conexiones fáciles de separar sin herramientas, llamadas *maintenance plugs* (EV 5.4.7, EV 5.4.8), y cada segmento tiene que poder sacarse del accu por separado, también sin herramientas.

## Los segmentos
Además de las celdas, que tienen que estar bien sujetas y poder refrigerarse de forma razonable (cosas que no DEBERÍAN ser nuestro problema), los segmentos necesitan electrónica.

Cada segmento tiene una pequeña placa, llamada **slave**, que mide la tensión de cada celda del segmento y varios sensores de temperatura (EV 5.8.3). Los slaves se conectan entre sí mediante un protocolo basado en UART diferencial, formando una daisy chain (conexión en anillo).

Hay dos cosas que conviene plantear bien desde el principio:
- **Dónde van los sensores de temperatura**: la normativa especifica cómo han de posicionarse (EV 5.8.5 a EV 5.8.8).
- **Cómo llegan las medidas al slave**: hace falta un cable pequeño de cada celda y de cada sensor de temperatura hasta la placa. Son muchos cables.

Además, es importante plantear bien cómo se van a conectar las celdas entre sí y con su maintenance plug, ya que esto es el *high current path* y tiene que aguantar toda la corriente que usan los motores sin fundirse.

## La zona de la electrónica
Tiene bastantes cosas, todas importantes (si falta una sola, ya no te dejan competir). Como estábamos hablando de los slaves, empezamos por cómo se conectan.

El ACCU tiene una placa principal, el **AMS** (Accumulator Management System), que realiza la mayoría de sus funciones y organiza las señales de todo lo demás. Tiene un conector al que llegan el principio y el final de la daisy chain de los slaves. Por ahí pregunta continuamente el valor actual de tensión y temperatura de cada celda y si alguna tiene o ha tenido un fallo. Si alguna lo tiene, indica el error.

Solo hay 3 fallos posibles: **tensión**, **temperatura** y **open wire** (un cable de medida suelto). Sus límites salen de la normativa (EV 5.8.4, EV 5.8.10), del datasheet de las celdas y de unos cálculos simples de propagación de error.

Además, el AMS:
- Controla los [AIR](#air-y-precarga), unos relés que conectan y desconectan la batería del resto del coche.
- Mide la tensión a ambos lados de los AIR de forma aislada, necesaria para la [TSAL](#tsal) y la [precarga](#air-y-precarga).
- Mide la corriente, necesaria para detectar sobrecorriente y para estimar la potencia y el estado de carga de la batería.
- Contiene la lógica de la [TSAL](#tsal).
- Contiene la lógica de [latching](#latching) de los fallos de AMS e [IMD](#imd).

## AIR y precarga
Los **AIR** (Accumulator Isolation Relays) son dos relés, uno en el polo positivo y otro en el negativo, que aíslan la batería del resto del coche cuando están abiertos (EV 5.6).

Los inversores tienen condensadores muy grandes a la entrada. Si se cerraran los AIR directamente, esos condensadores (descargados) se cargarían de golpe y el pico de corriente soldaría los contactos de los AIR, que ya no se podrían volver a abrir. Por eso se hace una **precarga** (EV 5.7):
1. Se cierra uno de los AIR y un relé de precarga que tiene una resistencia en serie, así los condensadores se cargan poco a poco.
2. El AMS compara la tensión a ambos lados de los AIR (por eso se mide en los dos).
3. Cuando la tensión del lado del coche llega al menos al 95 % de la del accu (EV 5.7.1), se cierra el otro AIR y se abre el relé de precarga.

## TSAL
La **TSAL** (Tractive System Active Light) es la luz que indica si hay alta tensión en el coche. Tiene que ser una única luz y no puede hacer nada más (EV 4.10.1):
- **Verde fija**: los AIR y la precarga están abiertos y no hay alta tensión fuera del accu (EV 4.10.3).
- **Roja parpadeando**: hay más de 60 V en el lado del coche (EV 4.10.2).

Por normativa, toda su lógica tiene que ser electrónica cableada, no programable (EV 4.10.9).

## IMD
El **IMD** (Insulation Monitoring Device) es un dispositivo comercial que mide continuamente el aislamiento entre el sistema de alta tensión y el chasis (la masa de baja tensión). Tiene que ser uno de los modelos concretos que pone la normativa, o un equivalente aprobado por los jueces (EV 6.3.2). Si el aislamiento baja de 500 Ω/V (EV 6.3.3), por ejemplo porque un cable de HV toca el chasis, da un fallo. Ese fallo se latchea y abre el shutdown circuit, lo que abre los AIR.

## Latching
Por normativa, los fallos de AMS y de IMD tienen que **guardarse con lógica no programable** (EV 6.1.6): aunque el fallo desaparezca, el coche no puede volver a activar la alta tensión solo. Solo se pueden resetear a mano, con un botón en un sitio no accesible para el piloto.
## Qué no he explicado todavía
- Medida de corriente
- DCDC (si es que sale)
