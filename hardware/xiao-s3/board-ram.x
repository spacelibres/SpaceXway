/* ESP32-S3, loaded by the ROM over USB. Use the esp-rs runtime sections,
   with the data and instruction aliases of SRAM kept disjoint. No XIP. */
INCLUDE "esp_hal_config.x"
INCLUDE "memory.x"
REGION_ALIAS("ROTEXT", iram_seg);
REGION_ALIAS("RWTEXT", iram_seg);
REGION_ALIAS("RODATA", dram_seg);
REGION_ALIAS("RWDATA", dram_seg);
REGION_ALIAS("RTC_FAST_RWTEXT", rtc_fast_seg);
REGION_ALIAS("RTC_FAST_RWDATA", rtc_fast_seg);
INCLUDE "esp_idf_boot.x"
INCLUDE "exception.x"
SECTIONS {
  INCLUDE "rwtext.x"
}
/* A ROM MEM_DATA transfer is padded to a word. Keep MEM_BEGIN's
   declared size identical, even when the last Xtensa instruction ends
   between words. Keep literal pools near their functions for L32R. */
SECTIONS {
  INCLUDE "esp_hal_init_sections.x"
  .text : ALIGN(4)
  {
    INCLUDE "text_init.x"
    *(.literal)
    *(.text.__post_init .text.__pre_init)
    *(.literal.* .text .text.*)
    . = ALIGN(4);
  } > ROTEXT
}
ASSERT((SIZEOF(.text) % 4) == 0, "unaligned USB ROM download")
SECTIONS {
  .alias_reserve (NOLOAD) :
  {
    . = MAX(., ADDR(.text) + SIZEOF(.text) - 0x6f0000);
    . = ALIGN(16);
  } > RWDATA
  INCLUDE "rwdata.x"
}
INCLUDE "rodata.x"
INCLUDE "rtc_fast.x"
INCLUDE "rtc_slow.x"
INCLUDE "stack.x"
INCLUDE "dram2.x"
INCLUDE "dcache_reclaimed.x"
INCLUDE "metadata.x"
INCLUDE "eh_frame.x"
INCLUDE "hal-defaults.x"
ASSERT(_stack_start - _stack_end >= 16384, "not enough stack")
