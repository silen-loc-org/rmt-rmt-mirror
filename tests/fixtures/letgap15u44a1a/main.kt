fun alone() {
    val b: String? = System.getenv("X")
    val c = b?.let { it.length }
    println(c)
}

fun withMap() {
    val b: String? = System.getenv("X")
    val c = b?.let { it.length }
    println(c)
    println(listOf(1).map { it + 1 })
}

fun withLater() {
    val b: String? = System.getenv("X")
    val d = 5
    val c = b?.let { it.length }
    println(c)
}

fun main() {
    alone()
    withMap()
    withLater()
}
