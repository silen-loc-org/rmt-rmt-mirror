// Row 15r44a1d: all-constant Double, Float and Long expressions with Int literals are folded by kotlinc.
const val SCALE = 2.5 + 2

fun mixed(): Double = (1.5 + 2) * 2 - 0.5
fun halfOf(x: Double): Double = x * (1.0 / 2)
fun floats(): Float = 2.5f * 2 + 1f / 4
fun longs(): Long = 3L * 2 - 1L shl 2
fun conversions(): Int = (9.99 + 0.5).toInt() + 2.7f.toLong().toInt()
fun modulo(): Double = 7.5 % 2 + (-7.5 % 2)
fun overflow(): Double = Double.MAX_VALUE * 2
fun zero(): Double = 0.0 * -1
fun cmp(): Boolean = 2.5 + 1 < 4 && 1L + 1 == 2L

fun main() {
    println(SCALE)
    println(mixed())
    println(halfOf(3.0))
    println(floats())
    println(longs())
    println(conversions())
    println(modulo())
    println(overflow())
    println(zero())
    println(cmp())
    println(1.0 / 0)
    println(1 / 0.0)
    println(-(2.5 + 1))
    println(0.1 + 0.2)
}
