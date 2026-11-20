import java.time.Clock
import java.time.Instant

object Stamps {
    fun stamp(clock: Clock = Clock.systemUTC()) = stamp(clock::instant)

    fun stamp(timeSource: () -> Instant) = timeSource()
}

fun main() {
    println(Stamps.stamp() != null)
}
