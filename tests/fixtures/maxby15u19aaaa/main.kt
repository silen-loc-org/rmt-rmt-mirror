fun main() {
    val ordered = linkedMapOf("z" to 26, "a" to 1, "m" to 13)
    println(ordered.entries.maxByOrNull { it.value }?.key)
}
