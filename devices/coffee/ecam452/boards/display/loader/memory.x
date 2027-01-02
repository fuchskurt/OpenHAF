/* STM32H7B0VB, the first four sectors of the flash, and the DTCM. */
MEMORY
{
    FLASH : ORIGIN = 0x08000000, LENGTH = 32K
    RAM : ORIGIN = 0x20000000, LENGTH = 128K
}
