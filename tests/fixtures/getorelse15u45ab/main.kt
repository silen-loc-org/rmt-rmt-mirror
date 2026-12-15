fun main() {
    val i = System.getenv("X")?.length ?: 3
    val v = longArrayOf(1L, 2L).getOrElse(i) { 5L }
    println(v)
}
