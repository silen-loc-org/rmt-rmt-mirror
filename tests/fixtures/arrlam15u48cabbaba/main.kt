fun main() {
    println(arrayOf(arrayOf("a", "b")).joinToString { it.joinToString() })
}
