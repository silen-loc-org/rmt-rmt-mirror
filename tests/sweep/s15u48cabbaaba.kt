// A single spread of a computed array of arrays into a generic and a concrete vararg.
fun <T> g(vararg x: T): Int = x.size

fun h(vararg x: Array<String>): String = x.joinToString("|") { it.joinToString(",") }

fun main() {
    val nested = Array(2) { arrayOf("a") }
    println(listOf(*nested).size)
    println(g(*nested))
    println(h(*nested))
    println(listOf(*nested)[1][0])
    val deep = Array(3) { i -> arrayOf("p$i", "q$i") }
    println(listOf(*deep).size)
    println(h(*deep))
    println(setOf(*Array(2) { arrayOf("z") }).size)
}
