import kotlin.time.Duration

class Box(val text: String)

fun Box.maxAge(duration: Duration): String = text + duration.inWholeSeconds

fun String.ttl(duration: Duration?): String = this + duration

fun main() {
    println(Box("a").maxAge(Duration.ZERO))
    println("b".ttl(null))
}
