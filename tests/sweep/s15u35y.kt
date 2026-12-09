// Unsigned conversions of constants and Java `static final` constants (rows 15u35v, 15u35y).
abstract class Shape15 {
    protected abstract fun area(): Int
    fun twice(): Int = area() * 2
}

class Sq15 : Shape15() {
    override fun area(): Int = 7
}

fun main() {
    println(Sq15().twice())
    println(java.lang.Integer.MAX_VALUE - 1)
    println(Integer.MIN_VALUE.toLong() * 2)
    println(300.toUInt())
    println(java.lang.Long.MIN_VALUE / -1)
}
