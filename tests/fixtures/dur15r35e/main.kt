import kotlin.time.Duration

fun fresh(age: Duration, lifetime: Duration?): Boolean = when {
    lifetime == null -> false
    age >= lifetime -> false
    else -> true
}

fun main() {
    println(fresh(Duration.ZERO, null))
    println(fresh(Duration.ZERO, Duration.ZERO))
}
