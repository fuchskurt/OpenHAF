/* STM32G070CB, behind the 4 KiB of the loader. The last 8 bytes of the flash hold
   the seal. */
MEMORY
{
    FLASH : ORIGIN = 0x08001000, LENGTH = 124K - 8
    RAM : ORIGIN = 0x20000000, LENGTH = 36K
}
