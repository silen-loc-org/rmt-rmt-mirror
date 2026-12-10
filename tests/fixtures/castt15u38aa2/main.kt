// `as T` of a primitive value to an unbounded type parameter: the value is boxed, then cast to the erasure
// (`Integer.valueOf; checkcast Object`, derived from kotlinc output).
class Box<T>(val v: T) {
    fun pack(x: Int): T = x.toLong() as T

    fun twice(x: Double): T = (x * 2) as T
}

fun <T> cast(x: Int): T = x as T

fun main() {
    println(Box("s").v)
    println(Box(1L).pack(4))
    println(Box(1.5).twice(2.0))
    println(cast<Int>(5))
}
