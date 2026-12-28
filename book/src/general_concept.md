# Concepto General
El Ter es un coche estilo formula diseñado para competir en Formula Student. Para esto tiene que cumplir toda la normativa de las respectivas competiciones. Esta se divide en 2 documentos principales, junto con documentos y sitios de soporte variados.
- [FSG Rules 2027 v1.1](https://www.formulastudent.de/fileadmin/user_upload/all/2027/rules/FS_Rules_2027_v1.1.pdf) El mas importante, cuidado de usar siempre la ultima versión.
- [FSG Event Handbook](https://www.formulastudent.de/fileadmin/user_upload/all/2027/rules/FSG27_Event_Handbook_v1.0.pdf) Hay uno por cada competicion, concreta cosas como los horarios. Para nosotros no suele ser relevante pero especifica el formato del datalogger y como ha de usarse el RES. Es importante usar siempre la ultima version de la competicion correspondiente.

# Electronica
Nosotros nos encargamos de la electronica del Ter. Nuestro trabajo abarca desde la electronica que controla el acumulador, hasta el control de bajo nivel del coche. Incluyendose la interfaz con el autonomo y sus actuadores. Pasando por todos los sistemas de seguridad y electronica que vuelven funcional el vehiculo.

## ¿Electronica? ¿Como?
Para cumplir con tantos objetivos de una forma razonable, se plantea un sistema modular. Principalmente el coche esta compuesto de varios sistemas (placa y lo que va conectado a la placa) que se conectan generalmente a traves de un mismo [conector comun](./main_lv_connector.md)
A un nivel MUY general existen los siguientes sistemas principales.
- El ACCU (acumulador/bateria)
- Los Inversores y Motores (motor y controlador del motor)
- Sistemas de bajo voltaje (pantalla, controlador general del coche...) <- en estos puntos suspensivos van muchas MUCHAS cosas

## [ACCU](./accu.md)
Para empezar a explicar todo, vamos a empezar con el ACCU. Por normativa este tiene que poder sacarse del coche y ha de almacenarse en un carrito, desde el que se tiene que poder cargar. Debido a estos requisitos, tiene que poder funcionar de forma mas o menos independiente, lo que lo vuelve un buen primer ejemplo del funcionamiento total.
