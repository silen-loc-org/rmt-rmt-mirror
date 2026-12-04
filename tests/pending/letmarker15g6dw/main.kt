package p
import java.time.Duration
open class CacheControlHeaderPart(open val name: String, val value: Duration) {
    fun toHeaderValue(): String = if (value.seconds >= 0) "$name=${value.seconds}" else ""
    fun replaceIn(header: String?): String = header?.let {
        header.split(",")
            .map { it.trim() }
            .filterNot { it.startsWith(name) }.plusElement(toHeaderValue())
            .joinToString(", ")
    } ?: toHeaderValue()
}
