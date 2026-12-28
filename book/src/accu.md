# ACCU
Visualmente es la caja gigante amarilla que hay en todo el medio del Ter. Esta hecho de kevlar y tiene que cumplir bastantes normas a nivel mecanico, las cuales no son nuestro problema.

Tiene 2 zonas principales, los packs, que ocupan la mayoria del espacio, son las propias celdas de la bateria, con una minima cantidad de electornica necesitada para medir el estado de cada una. Y la zona en la que esta toda la electronica. En nuestro caso (en 2027, si por algun motivo esto lo lee alguien en mas de un año, que me sorprenderia) todas las celdas estan en serie y la tension maxima del accu es de unos 550V. Las celdas tienen que estar separadas en segmentos, que estan limitados por normativa en tension maxima, energia maxima y masa (EV 5.3.4). Entre estos segmentos, tiene que haber conexiones faciles de separar (posible sin herramientas) llamadas maintenance plugs y tienen que poder sacarse individualmente (los segmentos) del accu sin el uso de herramientas.

## Los segmentos
Ademas de las celdas, que tiene que estar bien sujetas y ser posibles de refrigerar de forma razonable (cosas que no DEBERIAN de ser nuestro problema). Necesitan de electronica. Cada Segmento tiene una pequeña placa que es capaz de medir varios sensores de temperatura y la tension de cada celda del segmento (T 11.7.7). Estas placas se conectan entre si mediante un protocolo basado en el UART diferencial formando una daisy chain (conexion en anillo). Es importante colocar en el sitio adecuado los sensores de temperatura, ya que se especifica como han de posicionarse en la normativa y plantear una forma de conectar las medidas de tension a cada slave (slave es el nombre de estas placas que miden las tensiones de las celdas de cada segmento) (Es necesario un pequeño cable de cada celda a esta placa y de cada sensor de temperatura a esta placa, son muchos cables, por eso es importante plantear esto bien).

## La zona de la electronica
Tiene bastantes cosas bastante importante todas (si no tienes aunquesea una ya no te dejann competir), pero como estabamos hablando de los slaves, vamos a empezar explicando por como se conectan los slaves.

El ACCU tiene una placa principal, que realiza la mayoria de funciones del mismo y organiza las señales de todo lo demas. Se llama AMS (Accumulator Management System). Esta tiene un conector al que se conecta el principio y el final de la daisy chain de los slaves, y a traves de este cable pregunta todo el rato si alguna celda tiene o ha tenido un fallo de tension o temperatura, además del valor actual de la tension y temperatura medidas. Y en el caso de que alguna tenga un fallo, indica el error.

Aqui hay solo 3 fallos posibles, marcados por una mezcla de la normativa y el datasheet de las celdas utilizadas, junto a unos calculos simples de propagacion de error que hay que hacer. Son fallo de tension, temperatura y open wire.

Ademas de esto, esta placa hace varias cosas mas
- Controla los AIR, que son unos reles que conectan y desconectan la bateria del resto del coche
- Mide la tension actual a ambos lados de los AIR, que es importante para la logica de la [TSAL](./to_write.md) y [precarga](./to_write.md).
- Mide la corriente actual, necesaria para fallos de sobrecorriente y estimar la potencia y el estado de carga de la bateria
- La logica de la TSAL, que es la luz que indica si hay alta tension en el Ter en cada momento, segun su normativa
- Y la logica de latching, por normativa, los fallos de AMS y IMD, han de guardarse por hardware y solo ser reseteables desde un boton no accesible para el piloto.

## Que no he explicado todavia
AIR, Precarga
TSAL
Corriente
Latching
IMD
DCDC (Si es que sale)
Como funciona cada placa (esto deberia ser una pagina separada explicando que todas tiene un micro y un bus de can, porque en todsa es igual)
