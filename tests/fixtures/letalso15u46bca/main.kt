fun main() {
    val q = 5.also { }
    println(q + 1L)
    println(5.also { }.let { it + 1L })
}
