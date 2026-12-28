# Concepto General
El Ter es un coche tipo fórmula diseñado para competir en Formula Student. Para ello tiene que cumplir toda la normativa de las competiciones, que se divide en 2 documentos principales, además de otros documentos y sitios de soporte.
- [FSG Rules 2027 v1.1](https://www.formulastudent.de/fileadmin/user_upload/all/2027/rules/FS_Rules_2027_v1.1.pdf): el más importante. Cuidado de usar siempre la última versión.
- [FSG Event Handbook](https://www.formulastudent.de/fileadmin/user_upload/all/2027/rules/FSG27_Event_Handbook_v1.0.pdf): hay uno por competición y concreta cosas como los horarios. Para nosotros no suele ser relevante, pero especifica el formato del datalogger y cómo ha de usarse el RES. Hay que usar siempre la última versión de la competición correspondiente.

# Electrónica
Nosotros nos encargamos de la electrónica del Ter. Nuestro trabajo abarca desde la electrónica que controla el acumulador hasta el control de bajo nivel del coche, incluyendo la interfaz con el autónomo y sus actuadores, y pasando por todos los sistemas de seguridad y la electrónica que hacen funcional el vehículo.

## ¿Electrónica? ¿Cómo?
Para cumplir con tantos objetivos de forma razonable, se plantea un sistema modular. El coche está compuesto de varios sistemas (una placa y lo que va conectado a ella) que se conectan entre sí, generalmente, a través de un mismo [conector común](./main_lv_connector.md).

A un nivel MUY general, los sistemas principales son:
- El ACCU (acumulador/batería)
- Los inversores y motores (el motor y su controlador)
- Los sistemas de bajo voltaje (pantalla, controlador general del coche...) <- en estos puntos suspensivos van muchas MUCHAS cosas

## [ACCU](./accu.md)
Para empezar a explicarlo todo, empezamos por el ACCU. Por normativa tiene que poder sacarse del coche y guardarse en un carrito desde el que se pueda cargar. Por eso tiene que poder funcionar de forma más o menos independiente, lo que lo convierte en un buen primer ejemplo del funcionamiento general.

## Cómo se hacen las placas
Casi todas las placas comparten la misma base de hardware, así que no se diseñan desde cero cada vez.
- [Micro y parte común](./micro_parte_comun.md): el micro, la alimentación, el CAN y el conector, que son iguales en (casi) todas las placas.
