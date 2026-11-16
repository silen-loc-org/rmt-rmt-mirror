fun chain(a: String, b: String, c: Int): String = a + b + c + "!"

fun nested(a: String, b: String, c: String): String = a + (b + c)

fun literal(a: String): String = "x" + a + "y"

fun main() {
    println(chain("a", "b", 3))
    println(nested("a", "b", "c"))
    println(literal("m"))
}
