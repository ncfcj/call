package br.com.callserver.app

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

private val CLOCK = DateTimeFormatter.ofPattern("HH:mm")
private val SHORT = DateTimeFormatter.ofPattern("dd/MM")
private val SHORT_YEAR = DateTimeFormatter.ofPattern("dd/MM/yy")
private val LONG = DateTimeFormatter.ofPattern("d 'de' MMMM", Locale.forLanguageTag("pt-BR"))
private val MONTH = DateTimeFormatter.ofPattern("MMMM 'de' yyyy", Locale.forLanguageTag("pt-BR"))
private val LONG_YEAR =
    DateTimeFormatter.ofPattern("d 'de' MMMM 'de' yyyy", Locale.forLanguageTag("pt-BR"))

/** Datas e horas como as telas as mostram, no fuso do celular. */
class Times(private val zone: ZoneId = ZoneId.systemDefault(), private val now: Long) {
    private val today = day(now)

    fun day(ms: Long): LocalDate = Instant.ofEpochMilli(ms).atZone(zone).toLocalDate()

    fun clock(ms: Long): String = CLOCK.format(Instant.ofEpochMilli(ms).atZone(zone))

    /** "dezembro de 2026". */
    fun month(ms: Long): String = MONTH.format(day(ms))

    /** Na lista de conversas: a hora de hoje, "ontem", ou a data. */
    fun brief(ms: Long): String {
        val day = day(ms)
        return when {
            day == today -> clock(ms)
            day == today.minusDays(1) -> "ontem"
            day.year == today.year -> SHORT.format(day)
            else -> SHORT_YEAR.format(day)
        }
    }

    /** O título de cada dia, dentro da conversa. */
    fun title(day: LocalDate): String = when {
        day == today -> "Hoje"
        day == today.minusDays(1) -> "Ontem"
        day.year == today.year -> LONG.format(day)
        else -> LONG_YEAR.format(day)
    }
}
