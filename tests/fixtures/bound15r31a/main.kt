import java.time.Clock
import java.time.Instant

fun stamp(timeSource: () -> Instant): Instant = timeSource()

fun main(args: Array<String>) {
    val clock = Clock.systemUTC()
    println(stamp(clock::instant) != null)
}
