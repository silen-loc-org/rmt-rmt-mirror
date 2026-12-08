object Joiner {
    private fun List<String>.joined() = joinToString(", ")

    fun pair(left: String, right: String) = "$left=$right"

    fun describe(names: List<Int>): String =
        pair("names", names.map { name -> name.toString() }
            .joined())
}

fun main() {
    println(Joiner.describe(listOf(1, 2)))
}
