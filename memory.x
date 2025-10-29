MEMORY
{
  FLASH : ORIGIN = 0x08000000, LENGTH = 2M
  RAM : ORIGIN = 0x20000000, LENGTH = 320K
  CCMRAM : ORIGIN = 0x10000000, LENGTH = 64K

  /* External SDRAM  */ 
  /* pc0 conflicts with touch external interrupt, so you can't use both at the same time */
  SDRAM : ORIGIN = 0xC0000000, LENGTH = 16M
  
  /* External QSPI Flash  */
  QSPIFLASH : ORIGIN = 0x90000000, LENGTH = 16M
}

SECTIONS
{
  .sdram (NOLOAD) : ALIGN(4)
  {
    *(.sdram .sdram.*);
    . = ALIGN(4);
  } > SDRAM
}
