import java.time.Duration

class Ttl(val value: Duration) {
    fun positive(): String = if (value.seconds >= 0) "yes" else "no"
}

fun big(n: Long): Boolean = n > 5

fun negative(n: Long): Boolean = n < 0

fun main() {
    println(Ttl(Duration.ofSeconds(3)).positive())
    println(big(7L))
    println(negative(-1L))
}
