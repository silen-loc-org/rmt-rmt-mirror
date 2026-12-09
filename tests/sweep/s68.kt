infix fun Int.pow(e: Int): Int { var r = 1; repeat(e) { r *= this }; return r }
fun main() { println(2 pow 10) }
