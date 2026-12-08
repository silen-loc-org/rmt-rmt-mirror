import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneOffset.UTC
import java.time.format.DateTimeFormatter

typealias Parameters = List<Pair<String, String?>>

class C {
    companion object {
        fun parse(ps: Parameters): Instant? = ps.expires()

        private fun Parameters.expires(): Instant? = find { it.first.equals("Expires", true) }?.second?.parseDate()?.let { Instant.ofEpochSecond(it.toEpochSecond(UTC)) }

        private fun String.parseDate(): LocalDateTime? {
            for (supportedFormat in supportedFormats) {
                try {
                    return supportedFormat.parse(this).let { LocalDateTime.from(it) }
                } catch (_: Exception) {
                }
            }
            return null
        }
    }
}

private val supportedFormats = listOf(DateTimeFormatter.ISO_LOCAL_DATE_TIME)

fun main() {
    println(C.parse(listOf("Expires" to "2020-01-01T00:00:00")))
}
