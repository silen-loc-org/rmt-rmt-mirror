// Row 15u5b: a `val` local with a constant value compared is folded.
fun main() {
    val y = 5
    println(y > 0)
    val x = Int.MAX_VALUE
    println(x > 0)
}
