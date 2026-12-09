import java.time.Duration
import java.time.Instant

fun Duration.nonGenericExt(): Int = 1

fun <T : Any> T.genericExt(): T = this

fun <T : Comparable<T>> T.coerceIt(m: T): T = if (this > m) this else m

fun pA(a: Instant, b: Instant): Int = Duration.between(a, b).nonGenericExt()

fun pB(a: Instant, b: Instant): Duration = Duration.between(a, b).genericExt()

fun pC(a: Instant, b: Instant): Duration = Duration.between(a, b).coerceIt(Duration.ZERO)

fun pD(a: Instant, b: Instant): Duration = Duration.ZERO.coerceIt(Duration.between(a, b))

fun main() {
    val now = Instant.now()
    println(pA(now, now))
    println(pB(now, now))
    println(pC(now, now))
    println(pD(now, now))
}
