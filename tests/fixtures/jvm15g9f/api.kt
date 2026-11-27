package p

import java.time.Duration
import java.time.Duration.ZERO
import java.util.concurrent.CopyOnWriteArrayList

typealias Handler = (String) -> Int

object Clients {
    @JvmStatic
    @JvmName("create")
    operator fun invoke(): Handler = invoke(ZERO)

    @JvmStatic
    @JvmName("createWithTimeouts")
    @JvmOverloads
    operator fun invoke(
        read: Duration = ZERO,
        connect: Duration = ZERO,
        modify: (String) -> String = { it },
    ): Handler = { s: String -> modify(s).length + read.toMillis().toInt() + connect.toMillis().toInt() }

    private fun helper(x: Int): Int = x + 1
}

@JvmOverloads
fun StringBuilder.tagged(prefix: String = "[", suffix: String = "]"): String =
    insert(0, prefix).append(suffix).toString()

@Suppress("EqualsOrHashCode")
interface Message {
    val text: String
    fun header(name: String): Message
    fun body(value: String): Message
    fun describe(): String = "message $text"
}

@Suppress("EqualsOrHashCode")
interface Reply : Message {
    override fun header(name: String): Reply
    override fun body(value: String): Reply
    override fun describe(): String = "reply $text"
}

class Recording {
    private val received = CopyOnWriteArrayList<String>()
    val joined = StringBuilder().append("r").toString()
    fun text() = received.toString()
    fun size() = received.size
}
