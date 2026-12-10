// Class delegation with `by`, interface default methods, overrides, and extension functions on interfaces.
interface Logger {
    val prefix: String

    fun log(msg: String): String = "$prefix $msg"

    fun warn(msg: String): String = log("WARN $msg")
}

class ConsoleLogger(override val prefix: String) : Logger

class Quiet : Logger {
    override val prefix = "-"

    override fun log(msg: String): String = ""
}

interface Store {
    fun get(key: String): String?
    fun put(key: String, value: String)
    val size: Int
}

class MapStore : Store {
    private val map = HashMap<String, String>()

    override fun get(key: String): String? = map[key]

    override fun put(key: String, value: String) {
        map[key] = value
    }

    override val size: Int get() = map.size
}

class CountingStore(private val inner: Store) : Store by inner {
    var writes = 0
        private set

    override fun put(key: String, value: String) {
        writes++
        inner.put(key, value)
    }
}

class Service(logger: Logger, store: Store) : Logger by logger, Store by store {
    fun save(k: String, v: String): String {
        put(k, v)
        return log("saved $k")
    }
}

fun Logger.banner(): String = "== ${prefix.trim()} =="

fun Store.keysSummary(): String = "size=$size"

fun main() {
    val c = ConsoleLogger("[app]")
    println(c.log("start"))
    println(c.warn("low disk"))
    println(c.banner())
    println(Quiet().warn("x").isEmpty())
    val inner = MapStore()
    val counting = CountingStore(inner)
    counting.put("a", "1")
    counting.put("b", "2")
    counting.put("a", "3")
    println(counting.get("a"))
    println(counting.writes)
    println(counting.keysSummary())
    println(inner.size)
    val svc = Service(ConsoleLogger("[svc]"), counting)
    println(svc.save("c", "9"))
    println(svc.get("c"))
    println(svc.banner())
    println(svc.size)
}
