import java.time.Duration

fun a(shared: Boolean, sMax: Duration?, max: Duration?): Duration? {
    val maxAge = if (shared) sMax ?: max else max
    if (maxAge != null) return maxAge
    return null
}

fun b(max: Duration?): Duration? {
    if (max != null) return max
    return null
}

fun main() {
    println(a(true, null, Duration.ofSeconds(3)))
    println(b(Duration.ofSeconds(4)))
}
