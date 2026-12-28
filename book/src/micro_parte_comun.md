# Micro y parte común
Casi todas las placas del Ter tienen la misma base: un micro, su alimentación, un bus CAN y el mismo conector. Esta parte está en [`hardware-libs`](https://github.com/Tecnun-eRacing/ter-design/tree/main/hardware-libs) como hojas de KiCad reutilizables (`stm32f1_core`, `power`, `can` y `lv_connector`). Para hacer una placa nueva se copian estas hojas y solo se diseña lo específico de esa placa.

## Micro
El caso normal es un **STM32F103C8** (familia F1). Las placas que necesitan más potencia de cálculo o más periféricos, como el AMS o la ECU, usan un **STM32F405** (familia F4).

Alrededor del micro siempre hay lo mismo:
- **Condensadores de desacoplo**: uno de 100 nF junto a cada pin de alimentación (VDD), más alguno más grande. Sin ellos el micro puede reiniciarse o comportarse de forma rara.
- **Filtro de la alimentación analógica**: la alimentación del ADC (VDDA) pasa por una ferrita con sus condensadores, para que el ruido de la parte digital no afecte a las medidas.
- **Cristal de 8 MHz** (HSE), con sus condensadores de carga, que da un reloj preciso. CAN lo necesita para que todas las placas vayan a la misma velocidad.
- **Botón de reset** y **selector de BOOT** para elegir desde dónde arranca el micro.
- **Conector de debug SWD** (ARM de 10 pines), por el que se programa y se depura.

![Hoja stm32f1_core](./img/stm32f1_core.png)

## Alimentación
Cada placa recibe **24 V** por el conector y genera sus propias tensiones:
1. **24 V → 5 V**: convertidor buck TRACO **TSR 1-2450** (máximo 1 A).
2. **5 V → 3,3 V**: regulador lineal **LM1117-3.3**, que alimenta el micro y el transceptor de CAN.

![Hoja power](./img/power.png)

## CAN
CAN es un protocolo para mandar mensajes con un **ID** por un bus compartido entre todas las placas. Cada placa envía sus mensajes y lee los que le interesan. Si dos placas hablan a la vez, gana el mensaje con el **ID más bajo**, es decir, un ID más bajo significa más prioridad.

El bus son dos cables (CAN+ y CAN-) que van por todas las placas. La señal es diferencial, por lo que aguanta bien el ruido. En cada placa hay:
- **Transceptor TCAN3403-Q1**, que convierte las señales TX/RX del micro en la señal diferencial del bus.
- **Choke de modo común** (ACT45B) y **protección ESD** (NUP2105L), para filtrar ruido y proteger de descargas.
- **Terminación de 120 Ω** partida (2 × 60 Ω con un condensador a masa), activable con un solder jumper. Solo se activa en las dos placas de los extremos del bus.

![Hoja can](./img/can.png)

## Conector
Todas las placas se conectan con el mismo conector, un Molex Micro-Fit+ de 2×3 (212528-0600), que lleva los 24 V, masa y el bus CAN. En la página del [Main LV Connector](./main_lv_connector.md) se explica por qué se eligió este conector.
