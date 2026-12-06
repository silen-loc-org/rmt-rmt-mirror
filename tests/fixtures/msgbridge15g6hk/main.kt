interface Message {
    val headers: List<String>

    fun describe(): String

    fun header(name: String): String? = headers.firstOrNull { it == name }

    fun header(name: String, value: String): Message

    fun count(): Int = headers.size
}

interface Reply : Message {
    val code: Int

    override fun header(name: String, value: String): Reply

    override fun describe(): String = "reply $code"
}

data class MemoryReply(
    override val code: Int,
    override val headers: List<String> = listOf(),
    val version: String = "1"
) : Reply {
    override fun header(name: String, value: String) = copy(headers = headers + "$name=$value")

    override fun equals(other: Any?) = (other is Reply &&
        headers == other.headers &&
        code == other.code)
}

fun f(a: Int, items: List<String> = listOf()) = items.size + a

fun main() {
    val reply = MemoryReply(200).header("a", "b")
    println(reply.describe())
    println(reply.count())
    println(reply == MemoryReply(200, listOf("a=b")))
    println(f(1))
}
