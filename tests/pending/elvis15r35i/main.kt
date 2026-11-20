import kotlin.time.Duration

class Directives(val noCache: Boolean, val maxAge: Duration?, val minFresh: Duration?)

fun forces(req: Directives, age: Duration, lifetime: Duration): Boolean {
    val maxAgeExceeded = req.maxAge?.let { age > it } ?: false
    val minFreshMissed = req.minFresh?.let { lifetime - age < it } ?: false
    return req.noCache || maxAgeExceeded || minFreshMissed
}

fun main() {
    println(forces(Directives(false, null, null), Duration.ZERO, Duration.ZERO))
}
