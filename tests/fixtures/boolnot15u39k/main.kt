// `!` of a Boolean read from a type parameter: `Pair<String, Boolean>.second` is the erased Object.
fun flip(p: Pair<String, Boolean>): Boolean = !p.second

fun main() {
    println(flip(Pair("a", false)))
    println(flip(Pair("b", true)))
    val rows = listOf("x" to true, "y" to false)
    println(rows.filter { !it.second }.map { it.first })
}
