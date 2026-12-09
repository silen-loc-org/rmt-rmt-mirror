import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sqrt
fun root(d: Double): Double = sqrt(d)
fun main() {
    println(sqrt(16.0))
    println(root(25.0))
    println(2.0.pow(3.0))
    println(maxOf(2.5, 1.0))
    println(minOf(2.5, 1.0, 0.5))
    println(maxOf(3, 9, 4))
    println(minOf(3L, 9L))
    println(max(2, 9) * 2)
    println(min(2.0f, 3.0f))
    val m = maxOf(3, 9)
    println(m + 1)
}
