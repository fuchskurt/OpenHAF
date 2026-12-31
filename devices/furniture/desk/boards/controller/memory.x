/* STM32G070CB, behind the 4 KiB of the loader. The last 8 bytes before the
   records hold the seal, and the last three pages of the flash what the desk
   has learned, the notes on the position and the settings. */
MEMORY
{
    FLASH : ORIGIN = 0x08001000, LENGTH = 118K - 8
    RAM : ORIGIN = 0x20000000, LENGTH = 36K
}
