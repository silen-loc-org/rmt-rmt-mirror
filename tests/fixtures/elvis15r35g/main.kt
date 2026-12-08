import kotlin.time.Duration

class Directives(val maxAge: Duration?)

fun exceeded(req: Directives, age: Duration): Boolean {
    val maxAgeExceeded = req.maxAge?.let { age > it } ?: false
    return maxAgeExceeded
}

fun main() {
    println(exceeded(Directives(Duration.ZERO), Duration.ZERO))
}
