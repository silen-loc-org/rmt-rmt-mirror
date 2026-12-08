import kotlin.time.Duration

fun same(other: Duration?, age: Duration): Boolean = (other?.let { age <= it }) == true

fun main() {
    println(same(Duration.ZERO, Duration.ZERO))
}
