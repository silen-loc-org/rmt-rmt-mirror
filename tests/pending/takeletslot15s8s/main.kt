class Resp(val values: Map<String, String>) {
    fun header(name: String): String? = values[name]
}

class Store {
    val items = mutableSetOf<String>()

    fun drop(s: String) {
        items.remove(s)
    }

    fun v1(uri: String, response: Resp) {
        response.header("Location")?.takeIf(String::isNotBlank)?.let { drop(uri + it) }
    }

    fun v2(uri: String, response: Resp) {
        response.header("Location")?.takeIf { it.isNotBlank() }?.let { drop(uri + it) }
    }

    fun v3(uri: String, response: Resp) {
        response.header("Location")?.let { drop(uri + it) }
    }

    fun v4(uri: String, response: Resp) {
        val h = response.header("Location")
        h?.takeIf(String::isNotBlank)?.let { drop(uri + it) }
    }

    fun v5(uri: String, response: Resp) {
        response.header("Location")?.takeIf { it.isNotBlank() }
    }
}

fun main() {
    val s = Store()
    val r = Resp(mapOf("Location" to "b"))
    s.v1("a", r)
    s.v2("a", r)
    s.v3("a", r)
    s.v4("a", r)
    s.v5("a", r)
    println(s.items)
}
