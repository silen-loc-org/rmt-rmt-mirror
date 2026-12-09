import java.time.Duration
import java.time.Instant

class Cached(val receivedAt: Instant, val header: String?)

fun Cached.currentAge(now: Instant): Duration {
    val headerAge = header?.toLongOrNull()
    val base = if (headerAge == null) Duration.ZERO else Duration.ofSeconds(headerAge)
    return base.plus(Duration.between(receivedAt, now).coerceAtLeast(Duration.ZERO))
}

fun main() {
    val now = Instant.now()
    println(Cached(now, "12").currentAge(now))
}
