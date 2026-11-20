fun apply(values: List<String>): List<Unit?> = values.map { }

fun main() {
    val f: (String) -> Unit? = { }
    println(apply(listOf("a", "b")).size)
    println(f("x"))
}
