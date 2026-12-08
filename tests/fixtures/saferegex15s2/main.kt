class Page(private val headers: Map<String, String>) {
    fun header(name: String): String? = headers[name]
}

fun Page.location() = header("location")?.replace(";\\s*charset=.*$".toRegex(), "").orEmpty()

fun Page.plain() = header("location")?.replace("a", "b").orEmpty()

fun main() {
    println(Page(mapOf("location" to "/a; charset=utf-8")).location())
    println(Page(emptyMap()).plain())
}
