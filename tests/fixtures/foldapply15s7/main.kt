class Builder {
    val parts = mutableListOf<String>()
    fun header(name: String, value: String): Builder {
        parts.add(name + value)
        return this
    }
    fun method(name: String): Builder = header("method", name)
    fun build(): String = parts.joinToString()
}

fun build(headers: List<Pair<String, String>>, modifier: (Builder) -> Builder) =
    Builder()
        .apply {
            headers
                .filterNot { it.first == "host" }
                .fold(this) { acc, next -> acc.header(next.first, next.second) }
        }.method("GET")
        .let(modifier)
        .build()

fun main() {
    println(build(listOf("a" to "b"), { it }))
}
