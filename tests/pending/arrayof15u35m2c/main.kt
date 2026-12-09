// `arrayOf(1)` under an expected `Array<out Number>` takes the element type `Int` (kotlinc `anewarray
// java/lang/Integer`), not the expected `Number` (row 15u35m2c).
class Holder {
    val out: Array<out Number> = arrayOf(1)
}

fun main() {
    println(Holder().out.size)
}
