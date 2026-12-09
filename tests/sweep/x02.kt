infix fun Int.pow(e: Int): Long { var r = 1L; repeat(e) { r *= this }; return r }
fun main() { println(2 pow 10); println(3 pow 4) }
