// `as T` of a primitive value to a type parameter with a non-null bound (kotlinc: `checkNotNull` on the box,
// then the operand is loaded and boxed again). Refused by rmt, row 15u38aa3.
class Num<T : Number>(val v: T) {
    fun wrap(x: Int): T = x as T
}

fun main() {
    println(Num(3).wrap(4))
}
