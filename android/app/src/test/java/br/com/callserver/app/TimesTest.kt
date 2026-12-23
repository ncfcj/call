package br.com.callserver.app

import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import org.junit.Assert.assertEquals
import org.junit.Test

class TimesTest {
    private val zone = ZoneId.of("America/Sao_Paulo")
    private fun at(y: Int, m: Int, d: Int, h: Int = 12, min: Int = 0) =
        ZonedDateTime.of(y, m, d, h, min, 0, 0, zone).toInstant().toEpochMilli()

    private val times = Times(zone, at(2026, 1, 2, 0, 30))

    @Test
    fun `a lista mostra a hora de hoje, ontem ou a data`() {
        assertEquals("00:05", times.brief(at(2026, 1, 2, 0, 5)))
        assertEquals("ontem", times.brief(at(2026, 1, 1, 23, 59)))
        assertEquals("31/12/25", times.brief(at(2025, 12, 31)))
        assertEquals("02/01", Times(zone, at(2026, 6, 1)).brief(at(2026, 1, 2)))
    }

    @Test
    fun `cada dia da conversa tem um titulo`() {
        assertEquals("Hoje", times.title(LocalDate.of(2026, 1, 2)))
        assertEquals("Ontem", times.title(LocalDate.of(2026, 1, 1)))
        assertEquals("31 de dezembro de 2025", times.title(LocalDate.of(2025, 12, 31)))
        assertEquals("3 de março", Times(zone, at(2026, 6, 1)).title(LocalDate.of(2026, 3, 3)))
    }
}
