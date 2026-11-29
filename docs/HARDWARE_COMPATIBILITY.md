# Compatibilidad de hardware

CHROMA CORE controla exactamente lo que **OpenRGB** detecta. La compatibilidad real de cada placa, GPU o
memoria la determina la lista de dispositivos soportados de OpenRGB y, en última instancia, la detección
en tu equipo. Esta tabla es orientativa para tus perfiles de referencia; **no es una detección**.

## Perfil A

| Componente | Vía en OpenRGB | Expectativa |
|---|---|---|
| MSI Z390 Edge AC | MSI Mystic Light (USB HID) | Depende de la revisión del controlador; comprobar en la lista de OpenRGB |
| G.Skill Trident Z RGB (32 GB) | SMBus/ENE | Soportada; OpenRGB debe ejecutarse como administrador |
| NVIDIA RTX 2060 6 GB | I²C de GPU, según fabricante | Founders Edition sin RGB; modelos de partners a menudo soportados |
| Corsair Spec Delta (ventiladores) | — | Suelen ir a un controlador con botón sin interfaz de software → no controlables |
| NZXT 750 W | — | Sin RGB |
| i7‑9700K | — | Sin RGB; temperatura vía LibreHardwareMonitor |

## Perfil B

| Componente | Vía en OpenRGB | Expectativa |
|---|---|---|
| Gigabyte B450M DS3H | RGB Fusion 2 | Placa económica; según revisión puede no tener RGB controlable |
| T‑Force Delta RGB DDR4 | SMBus/ENE | Soportada; requiere administrador |
| NVIDIA GTX 1080 8 GB | I²C de GPU, según fabricante | Igual que arriba |
| Ryzen 5 5600X | — | Sin RGB; temperatura (Tctl) vía LibreHardwareMonitor |

## Notas

- La RAM y la placa por SMBus requieren el driver de OpenRGB (WinRing0 en 0.9, PawnIO en 1.0) y permisos de administrador **para OpenRGB**. CHROMA CORE no necesita privilegios.
- Las tiras/ventiladores ARGB conectados a la placa aparecen como zonas redimensionables: ajusta el nº de LEDs en *Devices → Zones*.
- Si OpenRGB no detecta un dispositivo, CHROMA CORE tampoco lo mostrará: no se añaden dispositivos manualmente.
