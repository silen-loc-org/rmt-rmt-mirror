import kotlin.time.Duration
import kotlin.time.toJavaDuration

fun maxAge(d: Duration): String = d.toJavaDuration().toString()

fun main() {
    println(maxAge(Duration.ZERO))
}
