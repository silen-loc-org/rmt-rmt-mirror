// `in` of a nullable element over a list or a set (row 15u39b): the `Iterable.contains` extension.
fun peek(i: Int): String? = if (i < 3) listOf("*", "/", "%")[i] else null
fun main() {
    val names: List<String> = listOf("a", "b")
    for (i in 0..4) {
        val p = peek(i)
        println("$i ${p in listOf("*", "/", "%")} ${p !in setOf("*")} ${p in names}")
    }
    val q: String? = "b"
    val none: String? = null
    println(q in names)
    println(none in names)
    println(peek(1) in listOf("/"))
}
