class Headers(val token: String, val contents: Map<String, String>) : Map<String, String> by contents {
    fun render() = "$token $size"
}

fun main() {
    val h = Headers("a", mapOf("k" to "v"))
    println(h.render())
    println(h["k"])
}
