// Row 15u5c2: a value class in a template is refused (its toString() is not lowered yet).
@JvmInline value class W(val x: String)
fun main() {
    val v = W("ab")
    println("x $v y")
}
