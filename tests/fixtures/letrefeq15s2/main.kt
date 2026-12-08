class Reply(private val headers: Map<String, String>, val redirect: Boolean) {
    fun header(name: String): String? = headers[name]
}

fun Reply.isRedirection(): Boolean =
    redirect && header("location")?.let(String::isNotBlank) == true

fun main() {
    println(Reply(mapOf("location" to "/a"), true).isRedirection())
    println(Reply(emptyMap(), true).isRedirection())
}
