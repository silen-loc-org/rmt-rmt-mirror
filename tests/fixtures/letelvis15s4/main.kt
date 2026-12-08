import java.time.Duration
import java.time.Instant

class C(val maxAge: Long?, val expires: Instant?)

class L(val cookie: C, val created: Instant) {
    fun isExpired(now: Instant) =
        (cookie.maxAge
            ?.let { maxAge -> Duration.between(created, now).seconds >= maxAge }
            ?: cookie.expires?.let { expires ->
                Duration.between(created, now).seconds > Duration.between(
                    created,
                    expires
                ).seconds
            }) == true
}

fun main() {
    println(L(C(null, null), Instant.EPOCH).isExpired(Instant.EPOCH))
}
