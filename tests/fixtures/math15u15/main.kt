import kotlin.math.abs
import kotlin.math.sqrt
import kotlin.math.round
import kotlin.math.floor
import kotlin.math.ceil
import kotlin.math.PI
import kotlin.math.max

fun half(d: Double) = sqrt(d)

fun main() {
    println(abs(3))
    println(abs(3L))
    println(abs(-2.5))
    println(abs(-2.5f))
    println(sqrt(16.0))
    println(Math.max(3, 9))
    println(maxOf(2.5, 1.0))
    println(minOf(2.5, 1.0, 0.5))
    println(max(2, 9) * 2)
    println(round(2.5))
    println(floor(-2.5))
    println(ceil(2.1))
    println(PI)
    val x = -3.5
    println(abs(x))
    println(half(16.0))
    val m = maxOf(3, 9)
    println(m + 1)
}
