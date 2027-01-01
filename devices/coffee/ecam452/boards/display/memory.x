/* STM32H7B0VB: the program is in the AXI SRAM up to the picture, and the data
   in the DTCM. */
MEMORY
{
    FLASH : ORIGIN = 0x24000000, LENGTH = 724K
    RAM : ORIGIN = 0x20000000, LENGTH = 128K
}
