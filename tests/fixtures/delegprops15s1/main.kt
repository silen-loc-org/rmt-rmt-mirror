interface Message {
    val headers: List<String>
    val version: String
    fun header(name: String): String? = headers.firstOrNull { it == name }
    fun header(name: String, value: String?): Message
    fun bodyString(): String = version
}

interface Req : Message {
    val method: String
    fun query(name: String): String?
    fun queries(name: String): List<String?>
    override fun header(name: String, value: String?): Req
}

data class Wrapped(val delegate: Req, val context: Map<String, Any?> = emptyMap()) : Req by delegate

fun main() {
    println(Wrapped::class.java.name)
}
