/* STM32H7B0VB: the last 256 KB of the AXI SRAM, into which the starter brings
   the firmware or the surface, and the DTCM. */
MEMORY
{
    FLASH : ORIGIN = 0x240C0000, LENGTH = 256K
    RAM : ORIGIN = 0x20000000, LENGTH = 128K
}
