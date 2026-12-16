fun main() {
    val m: Map<String, Int> = mapOf("name" to 1)
    val name: Int by m
    println(name)
}

fun labels() {
    val text: String by mapOf("text" to "hi")
    println(text)
}
