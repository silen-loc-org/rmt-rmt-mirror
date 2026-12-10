fun peek(i: Int): String? = if (i < 3) listOf("*", "/", "%")[i] else null
fun main() {
    val x: String? = peek(1)
    println(x in listOf("*", "/", "%"))
    println(x !in listOf("*", "/", "%"))
    println(x in setOf("a", "*"))
    val names: List<String> = listOf("a", "b")
    println(x in names)
    if (peek(2) in names) println("yes") else println("no")
    val y: String = "b"
    println(y in names)
    println(y in listOf("a", "b"))
    println(peek(0) !in setOf("*"))
}
