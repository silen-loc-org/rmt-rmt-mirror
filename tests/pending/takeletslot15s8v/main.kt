class Resp(val values: Map<String, String>) {
    fun header(name: String): String? = values[name]
}

class Store {
    val items = mutableSetOf<String>()

    fun v5(uri: String, response: Resp) {
        response.header("Location")?.takeIf { it.isNotBlank() }
    }
}

fun main() {
    val s = Store()
    s.v5("a", Resp(mapOf("Location" to "b")))
    println(s.items)
}
