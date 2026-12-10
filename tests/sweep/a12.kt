// Object declarations with state, an interface with a property, lazy, and a registry of handlers.
interface Handler {
    val priority: Int
    fun handle(msg: String): String?
}

object Registry {
    private val handlers = mutableListOf<Handler>()
    val size: Int get() = handlers.size

    fun register(h: Handler) {
        handlers.add(h)
        handlers.sortByDescending { it.priority }
    }

    fun dispatch(msg: String): String {
        for (h in handlers) {
            val out = h.handle(msg)
            if (out != null) return "${h.javaClass.simpleName}:$out"
        }
        return "unhandled($msg)"
    }
}

object Upper : Handler {
    override val priority = 1

    override fun handle(msg: String): String? =
        if (msg.all { it.isUpperCase() || !it.isLetter() }) msg.lowercase() else null
}

class Prefix(private val p: String, override val priority: Int) : Handler {
    override fun handle(msg: String): String? =
        if (msg.startsWith(p)) msg.removePrefix(p).trim() else null
}

object Stats {
    val computed: Long by lazy {
        println("computing stats")
        (1L..1000L).sum()
    }
    var hits = 0
}

fun main() {
    println(Registry.size)
    Registry.register(Upper)
    Registry.register(Prefix("cmd:", 5))
    Registry.register(Prefix("x", 3))
    println(Registry.size)
    for (m in listOf("HELLO", "cmd: run", "xylo", "plain text")) {
        println(Registry.dispatch(m))
    }
    println(Stats.hits)
    Stats.hits += 3
    println("before")
    println(Stats.computed)
    println(Stats.computed + Stats.hits)
    println(Upper === Upper)
    println(Upper.priority + Stats.hits)
    val anon = object : Handler {
        override val priority = 0

        override fun handle(msg: String): String? = msg.takeIf { it.isNotEmpty() }?.reversed()
    }
    Registry.register(anon)
    println(Registry.dispatch("abc"))
    println(Registry.dispatch(""))
}
