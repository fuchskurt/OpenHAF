/* STM32H7B0VB: the sectors of the flash behind the loader, without the 16 bytes
   of the seal, and the DTCM. */
MEMORY
{
    FLASH : ORIGIN = 0x08008000, LENGTH = 96K - 16
    RAM : ORIGIN = 0x20000000, LENGTH = 128K
}
