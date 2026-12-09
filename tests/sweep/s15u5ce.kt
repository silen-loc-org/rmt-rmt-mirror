// Row 15u5c2: a value class in a string template, its toString-impl (was refused before this row).
@JvmInline value class W(val x: String)
fun main() {
    val v = W("ab")
    println("x $v y")
}
