fun <T> g(vararg x: T): Int = x.size
fun h(vararg x: Array<String>): Int = x.size
fun main() {
    val nested = Array(2) { arrayOf("a") }
    println(listOf(*nested).size)
    println(g(*nested))
    println(h(*nested))
    println(listOf(*nested)[1][0])
}
